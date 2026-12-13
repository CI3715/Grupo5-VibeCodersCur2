//! Comandos Tauri de la sincronización y la cola (Entrega 7):
//!
//! - `sincronizar()` → `{ aplicados, pendientes, ignorados,
//!   ultima_sincronizacion, enviados, rechazados }`. Si falla, la promesa se
//!   rechaza con `{ sesion_vencida: true }` ("Tu sesión venció"),
//!   `{ sin_conexion: true }`, `{ sin_sesion: true }` o `{ mensaje }`.
//! - `estado_sincronizacion()` → `{ ultima_sincronizacion, pendientes, en_cola }`.
//! - `listar_pendientes()` → partes de gasto que esperan cuenta.
//! - `elegir_cuenta_grupo(...)` → registra la cuenta local y aplica pendientes.
//! - `obtener_cuenta_grupo(...)` → devuelve la cuenta local elegida, si existe.
//! - `listar_cola()` → gastos "pendiente de envío" y rechazados con su motivo.
//! - `reiniciar_cursor()` → solo para la demo.
//! - `registrar_gasto_grupo(...)`: los mismos argumentos que en la Entrega 6,
//!   ahora con cola e `Idempotency-Key` (ver [`manejar_registrar_gasto`]).
//!
//! La validación y las llamadas a los casos de uso viven en `logica`, para
//! poder probarlas sin el runtime de Tauri.

mod logica;

pub use logica::{
    CuentaGrupoElegidaDto, ErrorSincronizacionDto, EstadoSincronizacionDto, PendienteDto,
    ResultadoSincronizacionDto,
};

use aplicacion::puertos::GeneradorIds;
use serde_json::Value;
use tauri::ipc::Invoke;
use tauri::{AppHandle, Runtime, State, Wry};

use super::sesion::ErrorSesionDto;
use super::social::ReglaDto;
use crate::composicion::{Servicios, ServiciosSesion};
use crate::sincronizacion::base_sqlite::GastoEnCola;
use crate::sincronizacion::orquestador::{Fallo, RegistroGasto};
use crate::sincronizacion::{ServiciosSincronizacion, sincronizador, sincronizar_en_segundo_plano};

/// Guarda la cuenta elegida localmente y aplica los gastos pendientes de ese grupo.
#[tauri::command(rename_all = "snake_case")]
pub fn elegir_cuenta_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
    moneda_grupo: String,
    cuenta_id: String,
) -> Result<CuentaGrupoElegidaDto, ErrorSincronizacionDto> {
    logica::elegir_cuenta_grupo_en(&servicios, &grupo_id, &moneda_grupo, &cuenta_id)
}

#[tauri::command(rename_all = "snake_case")]
pub fn obtener_cuenta_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
) -> Result<Option<String>, ErrorSincronizacionDto> {
    logica::obtener_cuenta_grupo_en(&servicios, &grupo_id)
}

/// El botón "Sincronizar": envía la cola y trae los cambios.
#[tauri::command]
pub async fn sincronizar(
    servicios: State<'_, Servicios>,
    sesion: State<'_, ServiciosSesion>,
    sincronizacion: State<'_, ServiciosSincronizacion>,
) -> Result<ResultadoSincronizacionDto, ErrorSincronizacionDto> {
    let resultado = sincronizador(&servicios, &sesion, &sincronizacion)
        .sincronizar()
        .await;
    sincronizacion.anotar(&resultado);
    resultado.map(Into::into).map_err(Into::into)
}

/// Solo lectura local: funciona sin conexión y sin sesión.
#[tauri::command]
pub fn estado_sincronizacion(
    servicios: State<'_, Servicios>,
    sincronizacion: State<'_, ServiciosSincronizacion>,
) -> Result<EstadoSincronizacionDto, ErrorSincronizacionDto> {
    logica::estado_sincronizacion_en(&servicios, &sincronizacion)
}

#[tauri::command]
pub fn listar_pendientes(
    servicios: State<'_, Servicios>,
) -> Result<Vec<PendienteDto>, ErrorSincronizacionDto> {
    logica::listar_pendientes_en(&servicios)
}

/// `[{ orden, clave_idempotencia, grupo_id, cuerpo, estado, motivo_rechazo,
/// creado_en, actualizado_en }]`, donde `estado` es `"pendiente"` (pendiente
/// de envío) o `"rechazado"` (con `motivo_rechazo`). `cuerpo` es el gasto tal
/// como se enviará: concepto, monto, fecha, pagador y regla.
#[tauri::command]
pub fn listar_cola(
    sincronizacion: State<'_, ServiciosSincronizacion>,
) -> Result<Vec<GastoEnCola>, ErrorSincronizacionDto> {
    logica::listar_cola_en(&sincronizacion)
}

/// Solo para la demo: vuelve el cursor a 0. La siguiente sincronización
/// pide todo otra vez y el `origen_id` evita que algo se duplique.
#[tauri::command]
pub fn reiniciar_cursor(
    sincronizacion: State<'_, ServiciosSincronizacion>,
) -> Result<(), ErrorSincronizacionDto> {
    logica::reiniciar_cursor_en(&sincronizacion)
}

// --- Registrar gasto de grupo con cola -------------------------------------

/// Nombre con el que la interfaz llama al comando (el de la Entrega 6).
pub const COMANDO_REGISTRAR_GASTO: &str = "registrar_gasto_grupo";

/// Atiende `invoke('registrar_gasto_grupo', ...)` con la versión con cola.
///
/// `commands::social` también define un comando con ese nombre (Entrega 6,
/// sin `Idempotency-Key`, que el servidor nuevo rechaza con 400). Dos
/// comandos públicos con el mismo nombre chocan en el código que genera
/// Tauri, así que este es privado y se atiende aquí. `lib.rs` le pasa las
/// llamadas con este nombre antes que al resto. El de `social.rs` queda sin
/// registrar; cuando se borre, este puede volver a la lista normal.
pub(crate) fn manejar_registrar_gasto(invoke: Invoke<Wry>) -> bool {
    manejador::<Wry, _>(tauri::generate_handler![registrar_gasto_grupo])(invoke)
}

/// Fija el tipo de lo que devuelve `generate_handler!` cuando no se pasa
/// directo a `invoke_handler`.
pub(crate) fn manejador<R: Runtime, F>(f: F) -> F
where
    F: Fn(Invoke<R>) -> bool + Send + Sync + 'static,
{
    f
}

/// Mismos argumentos y validación que en la Entrega 6. Diferencias:
/// - la `Idempotency-Key` se genera aquí, una sola vez, y se guarda con el
///   gasto en la cola antes de enviarlo;
/// - sin conexión (o con el servidor caído) no falla: devuelve
///   `{ pendiente_de_envio: true, clave_idempotencia, grupo_id, concepto,
///   monto, fecha, pagador, regla }` y el gasto sale solo cuando vuelva la red;
/// - si se envía, se sincroniza en segundo plano para que la parte propia
///   llegue al libro.
///
/// Con éxito devuelve el gasto tal como lo guardó el servidor, igual que antes.
#[tauri::command(rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
async fn registrar_gasto_grupo(
    app: AppHandle,
    servicios: State<'_, Servicios>,
    sesion: State<'_, ServiciosSesion>,
    sincronizacion: State<'_, ServiciosSincronizacion>,
    grupo_id: String,
    concepto: String,
    monto: String,
    fecha: String,
    pagador: String,
    regla: ReglaDto,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = logica::cuerpo_gasto(&concepto, &monto, &fecha, &pagador, regla)?;
    let clave = sincronizacion.generador_ids.generar();

    let resultado = sincronizador(&servicios, &sesion, &sincronizacion)
        .registrar_gasto(&grupo_id, &cuerpo, &clave)
        .await;

    match resultado {
        Ok(RegistroGasto::Enviado(gasto)) => {
            tauri::async_runtime::spawn(async move {
                sincronizar_en_segundo_plano(&app).await;
            });
            Ok(gasto)
        }
        Ok(RegistroGasto::EnCola { clave_idempotencia }) => {
            sincronizacion.marcar_sin_conexion();
            Ok(logica::respuesta_en_cola(
                &grupo_id,
                &clave_idempotencia,
                &cuerpo,
            ))
        }
        Err(Fallo::SinSesion | Fallo::SesionVencida) => {
            Err(ErrorSesionDto::SinSesion { sin_sesion: true })
        }
        Err(Fallo::Rechazado { campo, mensaje }) => Err(ErrorSesionDto::Mensaje { campo, mensaje }),
        Err(Fallo::SinConexion) => Err(ErrorSesionDto::SinConexion { sin_conexion: true }),
        Err(Fallo::Interno(detalle)) => Err(ErrorSesionDto::general(
            detalle,
            "No se pudo guardar el gasto en este dispositivo.",
        )),
    }
}
