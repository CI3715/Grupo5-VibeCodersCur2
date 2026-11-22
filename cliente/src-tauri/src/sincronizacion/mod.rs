//! Sincronización con el servidor y cola de gastos de grupo (Entrega 7).
//!
//! La información solo baja: el servidor entrega a cada usuario sus partes de
//! los gastos de grupo y la app decide localmente en qué cuenta aplicarlas.
//! Hacia el servidor solo sube lo que ya subía en la Entrega 6 (el gasto de
//! grupo) y el cursor en la URL. Nunca una cuenta, un saldo ni la cuenta
//! elegida para un grupo.
//!
//! - [`contrato`]: forma de `GET /cambios`.
//! - [`servidor`]: las dos llamadas HTTP, con `Idempotency-Key`.
//! - [`base_sqlite`]: tablas `cola_gastos` y `estado_sincronizacion`.
//! - [`aplicador`]: adapta la respuesta HTTP al caso de uso `AplicarCambios`.
//! - [`orquestador`]: el bucle de `GET /cambios` y el envío de la cola.
//!
//! Este archivo arma las piezas reales y los disparadores automáticos.

pub mod aplicador;
pub mod base_sqlite;
pub mod contrato;
pub mod orquestador;
pub mod servidor;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use infraestructura::GeneradorIdsUuid;
use infraestructura::RelojSistema;
use infraestructura::sqlite_eventos::{AlmacenEventosSqlite, ruta_base_datos};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::adaptadores::AlmacenSesionKeyring;
use crate::commands::sincronizacion::{ErrorSincronizacionDto, ResultadoSincronizacionDto};
use crate::composicion::{Servicios, ServiciosSesion};
use aplicador::AplicadorLibro;
use base_sqlite::BaseSincronizacion;
use orquestador::{Fallo, ResultadoSincronizacion, Sincronizador};
use servidor::ServidorSincronizacionHttp;

/// Cada cuánto se sincroniza sola la app con conexión.
const INTERVALO: Duration = Duration::from_secs(5 * 60);
/// Cada cuánto se revisa si volvió la conexión (o si ya toca el intervalo).
const REVISION: Duration = Duration::from_secs(30);

/// Evento que la app emite a la interfaz después de cada sincronización
/// automática. La carga es [`AvisoSincronizacion`].
pub const EVENTO_SINCRONIZACION: &str = "sincronizacion";

pub struct ServiciosSincronizacion {
    pub servidor: ServidorSincronizacionHttp,
    pub base: BaseSincronizacion,
    /// Genera la `Idempotency-Key` de cada gasto, una sola vez al encolarlo.
    pub generador_ids: GeneradorIdsUuid,
    /// true si el último intento no encontró al servidor: los disparadores
    /// reintentan cada [`REVISION`] en vez de esperar el intervalo completo.
    sin_conexion: AtomicBool,
    /// Evita que dos sincronizaciones automáticas se pisen. Las que pide el
    /// usuario no lo miran: sincronizar dos veces a la vez no duplica nada
    /// (origen_id e Idempotency-Key), solo gasta una petición de más.
    automatica_en_curso: AtomicBool,
}

impl ServiciosSincronizacion {
    /// Debe llamarse después de `Servicios::abrir`, que crea y migra la base.
    pub fn abrir(directorio_datos: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let ruta = ruta_base_datos(directorio_datos)?;
        Ok(Self {
            servidor: ServidorSincronizacionHttp::desde_entorno(),
            base: BaseSincronizacion::abrir(&ruta)?,
            generador_ids: GeneradorIdsUuid,
            sin_conexion: AtomicBool::new(false),
            automatica_en_curso: AtomicBool::new(false),
        })
    }

    /// Anota si el último intento encontró al servidor.
    pub fn anotar<T>(&self, resultado: &Result<T, Fallo>) {
        let sin_red = matches!(resultado, Err(Fallo::SinConexion));
        self.sin_conexion.store(sin_red, Ordering::SeqCst);
    }

    pub fn marcar_sin_conexion(&self) {
        self.sin_conexion.store(true, Ordering::SeqCst);
    }
}

pub type SincronizadorApp<'a> = Sincronizador<
    'a,
    ServidorSincronizacionHttp,
    AlmacenSesionKeyring,
    RelojSistema,
    AlmacenEventosSqlite,
    AplicadorLibro<
        'a,
        infraestructura::GeneradorIdsUuid,
        infraestructura::identificador_dispositivo::IdentificadorDispositivoArchivo,
    >,
>;

/// Arma el sincronizador con las piezas reales de la app.
pub fn sincronizador<'a>(
    servicios: &'a Servicios,
    sesion: &'a ServiciosSesion,
    sincronizacion: &'a ServiciosSincronizacion,
) -> SincronizadorApp<'a> {
    Sincronizador {
        servidor: &sincronizacion.servidor,
        sesion: &sesion.almacen,
        reloj: &sesion.reloj,
        libro: &servicios.almacen,
        base: &sincronizacion.base,
        aplicador: AplicadorLibro {
            generador_ids: &servicios.generador_ids,
            dispositivo: &servicios.dispositivo,
        },
    }
}

/// Lo que la interfaz recibe en el evento [`EVENTO_SINCRONIZACION`]: la
/// misma forma que devuelve el comando `sincronizar`, en éxito
/// (`{ aplicados, pendientes, ignorados, ultima_sincronizacion, ... }`) o en
/// error (`{ sesion_vencida: true }` o `{ sin_conexion: true }`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum AvisoSincronizacion {
    Ok(ResultadoSincronizacionDto),
    Error(ErrorSincronizacionDto),
}

/// Sincroniza en segundo plano y avisa a la interfaz. Si ya hay otra
/// automática en curso, no hace nada. Sin sesión tampoco avisa: no hay nada
/// que mostrar.
pub async fn sincronizar_en_segundo_plano<R: Runtime>(
    app: &AppHandle<R>,
) -> Option<Result<(), Fallo>> {
    let sincronizacion = app.state::<ServiciosSincronizacion>();
    if sincronizacion
        .automatica_en_curso
        .swap(true, Ordering::SeqCst)
    {
        return None;
    }

    let servicios = app.state::<Servicios>();
    let sesion = app.state::<ServiciosSesion>();
    let resultado: Result<ResultadoSincronizacion, Fallo> =
        sincronizador(&servicios, &sesion, &sincronizacion)
            .sincronizar()
            .await;
    sincronizacion.anotar(&resultado);
    sincronizacion
        .automatica_en_curso
        .store(false, Ordering::SeqCst);

    let aviso = match &resultado {
        Ok(r) => Some(AvisoSincronizacion::Ok(r.clone().into())),
        Err(Fallo::SesionVencida | Fallo::SinConexion) => resultado
            .clone()
            .err()
            .map(|f| AvisoSincronizacion::Error(f.into())),
        Err(Fallo::SinSesion) => None,
        Err(otro) => {
            log::error!("Sincronización automática: {otro:?}");
            None
        }
    };
    if let Some(aviso) = aviso
        && let Err(e) = app.emit(EVENTO_SINCRONIZACION, aviso)
    {
        log::error!("No se pudo avisar la sincronización a la interfaz: {e}");
    }
    Some(resultado.map(|_| ()))
}

/// Lanza la sincronización automática en un hilo propio:
/// - al abrir la app (si hay sesión),
/// - cada [`INTERVALO`],
/// - y cada [`REVISION`] mientras no haya conexión, para enviar la cola en
///   cuanto vuelva la red.
///
/// Los otros dos disparadores son el botón (`sincronizar`) y registrar un
/// gasto de grupo (ver `commands::sincronizacion`).
pub fn iniciar_disparadores<R: Runtime>(app: AppHandle<R>) {
    let resultado = thread::Builder::new()
        .name("sincronizacion".to_string())
        .spawn(move || {
            let mut ultima: Option<Instant> = None;
            loop {
                let sin_red = app
                    .state::<ServiciosSincronizacion>()
                    .sin_conexion
                    .load(Ordering::SeqCst);
                let toca = match ultima {
                    None => true,
                    Some(momento) => sin_red || momento.elapsed() >= INTERVALO,
                };
                if toca {
                    tauri::async_runtime::block_on(sincronizar_en_segundo_plano(&app));
                    ultima = Some(Instant::now());
                }
                thread::sleep(REVISION);
            }
        });
    if let Err(e) = resultado {
        log::error!("No se pudo iniciar la sincronización automática: {e}");
    }
}
