//! La orquestación de la Entrega 7: vaciar la cola de gastos y traer los
//! cambios del servidor.
//!
//! Orden de una sincronización:
//! 1. Se envía la cola, en orden. Así el gasto propio vuelve en el mismo
//!    `GET /cambios` y el usuario lo ve aplicado de una vez.
//! 2. Se pide `GET /cambios` desde el cursor guardado, en bucle mientras
//!    `hay_mas`. Cada lote se entrega al [`AplicadorCambios`], que guarda los
//!    movimientos y el nuevo cursor en una sola transacción.
//!
//! Un 401 en cualquier paso detiene todo, olvida la sesión y devuelve
//! [`Fallo::SesionVencida`] ("Tu sesión venció"). Sin conexión se detiene sin
//! perder nada: la cola sigue ahí y el cursor no avanzó.

use std::fmt::Debug;
use std::sync::Mutex;

use aplicacion::casos_uso::{CerrarSesion, ObtenerTokenVigente};
use aplicacion::puertos::{AlmacenEventos, AlmacenSesion, ErrorClienteSocial, Reloj};
use serde_json::Value;

use super::aplicador::{AplicadorCambios, ResumenLote};
use super::base_sqlite::{BaseSincronizacion, EstadoEnCola};
use super::servidor::ServidorSincronizacion;

/// Tope de lotes por sincronización (100 eventos cada uno). Evita un bucle
/// sin fin si el servidor dijera `hay_mas` para siempre.
const MAXIMO_LOTES: usize = 1_000;

/// Por qué no se pudo completar una operación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// Nunca inició sesión o la sesión guardada ya venció por fecha.
    SinSesion,
    /// El servidor respondió 401: se olvidó la sesión.
    SesionVencida,
    SinConexion,
    /// El servidor rechazó el gasto (400, 403, 404, 409...). El mensaje ya
    /// viene en español desde el servidor.
    Rechazado {
        campo: Option<String>,
        mensaje: String,
    },
    /// Error del servidor (5xx) o del almacén local. El texto es para el
    /// log, nunca para la interfaz.
    Interno(String),
}

/// Qué pasó con cada gasto que se intentó enviar.
#[derive(Debug, Clone, PartialEq)]
pub enum ResultadoEnvio {
    /// 201 nuevo o 200 clave ya procesada: el cuerpo de la respuesta.
    Enviado(Value),
    Rechazado {
        campo: Option<String>,
        mensaje: String,
    },
}

/// Lo que pasó al vaciar la cola.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InformeCola {
    /// `(clave_idempotencia, resultado)` de cada gasto intentado, en orden.
    pub resultados: Vec<(String, ResultadoEnvio)>,
    /// Si se detuvo antes de terminar (sin conexión, 401, 5xx), por qué. Lo
    /// que quedó sin intentar sigue pendiente para el próximo intento.
    pub detenida_por: Option<Fallo>,
}

impl InformeCola {
    fn contar(&self, enviado: bool) -> u32 {
        self.resultados
            .iter()
            .filter(|(_, r)| matches!(r, ResultadoEnvio::Enviado(_)) == enviado)
            .count() as u32
    }
}

/// Resultado de una sincronización completa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoSincronizacion {
    pub aplicados: u32,
    /// Total de partes que esperan cuenta, no solo las de esta vez: es lo
    /// que la interfaz muestra en el aviso.
    pub pendientes: u32,
    pub ignorados: u32,
    pub ultima_sincronizacion: Option<String>,
    /// Gastos de la cola enviados y rechazados en esta sincronización.
    pub enviados: u32,
    pub rechazados: u32,
}

/// Resultado de registrar un gasto de grupo.
#[derive(Debug, Clone, PartialEq)]
pub enum RegistroGasto {
    /// El servidor lo aceptó: el gasto tal como lo guardó.
    Enviado(Value),
    /// No se pudo enviar ahora (sin conexión o error del servidor): queda en
    /// la cola con su clave y se envía solo cuando vuelva la red.
    EnCola { clave_idempotencia: String },
}

/// Las piezas que necesita la sincronización. Se arma en cada llamada con
/// referencias a los servicios de la app.
pub struct Sincronizador<'a, S, A, R, L, P> {
    pub servidor: &'a S,
    pub sesion: &'a A,
    pub reloj: &'a R,
    pub libro: &'a Mutex<L>,
    pub base: &'a BaseSincronizacion,
    pub aplicador: P,
}

impl<S, A, R, L, P> Sincronizador<'_, S, A, R, L, P>
where
    S: ServidorSincronizacion + Sync,
    A: AlmacenSesion + Sync,
    R: Reloj + Sync,
    L: AlmacenEventos + Send,
    L::Error: Debug,
    P: AplicadorCambios + Sync,
{
    /// Envía la cola y trae todos los cambios pendientes.
    pub async fn sincronizar(&self) -> Result<ResultadoSincronizacion, Fallo> {
        let token = self.token()?;

        let cola = self.vaciar_cola_con(&token).await;
        // Sin conexión, 401 o 5xx al enviar: GET /cambios fallaría igual.
        if let Some(fallo) = cola.detenida_por.clone() {
            return Err(fallo);
        }

        let resumen = self.traer_cambios(&token).await?;

        let pendientes = self.con_libro(|l| l.listar_pendientes())?.len() as u32;
        let ultima_sincronizacion = self.base.ultima_sincronizacion().map_err(interno)?;
        Ok(ResultadoSincronizacion {
            aplicados: resumen.aplicados,
            pendientes,
            ignorados: resumen.ignorados,
            ultima_sincronizacion,
            enviados: cola.contar(true),
            rechazados: cola.contar(false),
        })
    }

    /// Guarda el gasto en la cola con su clave y luego intenta vaciar la
    /// cola. La clave se persiste antes de tocar la red: si la app se cierra
    /// a mitad del envío, el reintento usa la misma y el servidor responde
    /// 200 con el gasto ya creado en vez de duplicarlo.
    pub async fn registrar_gasto(
        &self,
        grupo_id: &str,
        cuerpo: &Value,
        clave: &str,
    ) -> Result<RegistroGasto, Fallo> {
        let token = self.token()?;
        self.base
            .encolar(clave, grupo_id, cuerpo, &self.reloj.ahora())
            .map_err(interno)?;

        let informe = self.vaciar_cola_con(&token).await;

        match informe.resultados.into_iter().find(|(c, _)| c == clave) {
            Some((_, ResultadoEnvio::Enviado(gasto))) => Ok(RegistroGasto::Enviado(gasto)),
            Some((_, ResultadoEnvio::Rechazado { campo, mensaje })) => {
                Err(Fallo::Rechazado { campo, mensaje })
            }
            None => match informe.detenida_por {
                Some(Fallo::SesionVencida) => Err(Fallo::SesionVencida),
                _ => Ok(RegistroGasto::EnCola {
                    clave_idempotencia: clave.to_string(),
                }),
            },
        }
    }

    /// Envía la cola en orden. Un rechazo saca ese gasto de la cola con su
    /// motivo y se sigue con el siguiente. Sin conexión, 401 o 5xx detienen
    /// el envío: lo que falta se reintenta después, con la misma clave.
    /// Solo lo usan las pruebas: en la app la cola sale dentro de
    /// `sincronizar` y `registrar_gasto`.
    #[cfg(test)]
    pub async fn vaciar_cola(&self) -> Result<InformeCola, Fallo> {
        let token = self.token()?;
        Ok(self.vaciar_cola_con(&token).await)
    }

    async fn vaciar_cola_con(&self, token: &str) -> InformeCola {
        let mut informe = InformeCola::default();
        let por_enviar = match self.base.por_enviar() {
            Ok(cola) => cola,
            Err(e) => {
                informe.detenida_por = Some(interno(e));
                return informe;
            }
        };

        for gasto in por_enviar {
            debug_assert_eq!(gasto.estado, EstadoEnCola::Pendiente);
            let cuerpo = gasto.cuerpo.to_string();
            let respuesta = self
                .servidor
                .enviar_gasto(token, &gasto.grupo_id, &cuerpo, &gasto.clave_idempotencia)
                .await;
            let ahora = self.reloj.ahora();
            let clave = gasto.clave_idempotencia;

            let resultado = match respuesta {
                Ok(texto) => {
                    if let Err(e) = self.base.marcar_enviado(&clave, &ahora) {
                        informe.detenida_por = Some(interno(e));
                        return informe;
                    }
                    ResultadoEnvio::Enviado(serde_json::from_str(&texto).unwrap_or(Value::Null))
                }
                Err(ErrorClienteSocial::Rechazada {
                    estado,
                    mensaje,
                    campo,
                    ..
                }) if estado != 401 => {
                    if let Err(e) = self.base.marcar_rechazado(&clave, &mensaje, &ahora) {
                        informe.detenida_por = Some(interno(e));
                        return informe;
                    }
                    ResultadoEnvio::Rechazado { campo, mensaje }
                }
                Err(error) => {
                    informe.detenida_por = Some(self.fallo_de_red(error));
                    return informe;
                }
            };
            informe.resultados.push((clave, resultado));
        }
        informe
    }

    async fn traer_cambios(&self, token: &str) -> Result<ResumenLote, Fallo> {
        let mut resumen = ResumenLote::default();

        for _ in 0..MAXIMO_LOTES {
            let desde = self.con_libro(|l| l.cursor_sincronizacion())?;
            let mut lote = self
                .servidor
                .leer_cambios(token, desde)
                .await
                .map_err(|e| self.fallo_de_red(e))?;
            // El cursor nunca retrocede por una respuesta rara del servidor.
            lote.cursor = lote.cursor.max(desde);

            let ahora = self.reloj.ahora();
            let mut libro = self
                .libro
                .lock()
                .map_err(|_| Fallo::Interno("el libro quedó bloqueado".to_string()))?;
            let parcial = self
                .aplicador
                .aplicar(&mut *libro, &lote, &ahora)
                .map_err(Fallo::Interno)?;
            drop(libro);
            resumen.sumar(parcial);

            if !lote.hay_mas {
                return Ok(resumen);
            }
            if lote.cursor == desde {
                log::warn!("GET /cambios dijo hay_mas sin avanzar el cursor ({desde})");
                return Ok(resumen);
            }
        }
        log::warn!("Se alcanzó el tope de {MAXIMO_LOTES} lotes en una sincronización");
        Ok(resumen)
    }

    fn token(&self) -> Result<String, Fallo> {
        ObtenerTokenVigente::nuevo(self.sesion, self.reloj)
            .ejecutar()
            .map_err(interno)?
            .ok_or(Fallo::SinSesion)
    }

    /// Toma el libro solo mientras dura `f`: nunca se retiene durante una
    /// espera de red.
    fn con_libro<T>(&self, f: impl FnOnce(&mut L) -> Result<T, L::Error>) -> Result<T, Fallo> {
        let mut libro = self
            .libro
            .lock()
            .map_err(|_| Fallo::Interno("el libro quedó bloqueado".to_string()))?;
        f(&mut libro).map_err(interno)
    }

    fn fallo_de_red(&self, error: ErrorClienteSocial) -> Fallo {
        match error {
            ErrorClienteSocial::SinConexion => Fallo::SinConexion,
            error if error.es_no_autorizado() => {
                if let Err(e) = CerrarSesion::nuevo(self.sesion).ejecutar() {
                    log::error!("No se pudo borrar la sesión rechazada: {e:?}");
                }
                Fallo::SesionVencida
            }
            ErrorClienteSocial::Rechazada {
                estado, mensaje, ..
            } => Fallo::Interno(format!("el servidor respondió {estado}: {mensaje}")),
            ErrorClienteSocial::Inesperada(detalle) => Fallo::Interno(detalle),
        }
    }
}

fn interno(error: impl Debug) -> Fallo {
    Fallo::Interno(format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::future::{Future, ready};

    use aplicacion::fakes::{AlmacenSesionMemoria, RelojFalso};
    use aplicacion::puertos::{
        GeneradorIds, IdentificadorDispositivo, SesionGuardada, UsuarioSocial,
    };
    use serde_json::json;

    use super::*;
    use crate::sincronizacion::aplicador::AplicadorLibro;
    use crate::sincronizacion::base_sqlite::pruebas::ArchivoTemporal;
    use crate::sincronizacion::contrato::{CambioRemoto, LoteRemoto};

    const AHORA: &str = "2026-11-21T12:00:00Z";
    const VENCE: &str = "2026-11-21T13:00:00Z";

    struct GeneradorTest;

    impl GeneradorIds for GeneradorTest {
        fn generar(&self) -> String {
            "evento-test".to_string()
        }
    }

    struct DispositivoTest;

    impl IdentificadorDispositivo for DispositivoTest {
        fn obtener(&self) -> String {
            "dispositivo-test".to_string()
        }
    }

    /// Servidor de mentira con respuestas en fila: cada llamada toma la
    /// siguiente. Guarda todo lo que se le pidió.
    #[derive(Default)]
    struct ServidorFalso {
        respuestas_gastos: Mutex<VecDeque<Result<String, ErrorClienteSocial>>>,
        respuestas_cambios: Mutex<VecDeque<Result<LoteRemoto, ErrorClienteSocial>>>,
        gastos_recibidos: Mutex<Vec<(String, String, String)>>,
        cursores_pedidos: Mutex<Vec<i64>>,
    }

    impl ServidorFalso {
        fn al_enviar(&self, r: Result<&str, ErrorClienteSocial>) -> &Self {
            self.respuestas_gastos
                .lock()
                .unwrap()
                .push_back(r.map(str::to_string));
            self
        }
        fn al_pedir_cambios(&self, r: Result<LoteRemoto, ErrorClienteSocial>) -> &Self {
            self.respuestas_cambios.lock().unwrap().push_back(r);
            self
        }
        /// `(grupo_id, cuerpo, clave)` de cada envío.
        fn gastos(&self) -> Vec<(String, String, String)> {
            self.gastos_recibidos.lock().unwrap().clone()
        }
        fn claves(&self) -> Vec<String> {
            self.gastos().into_iter().map(|(_, _, k)| k).collect()
        }
        fn cursores(&self) -> Vec<i64> {
            self.cursores_pedidos.lock().unwrap().clone()
        }
    }

    impl ServidorSincronizacion for ServidorFalso {
        fn leer_cambios(
            &self,
            _token: &str,
            desde: i64,
        ) -> impl Future<Output = Result<LoteRemoto, ErrorClienteSocial>> + Send {
            self.cursores_pedidos.lock().unwrap().push(desde);
            let r = self
                .respuestas_cambios
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(LoteRemoto {
                    eventos: vec![],
                    cursor: desde,
                    hay_mas: false,
                }));
            ready(r)
        }

        fn enviar_gasto(
            &self,
            _token: &str,
            grupo_id: &str,
            cuerpo: &str,
            clave: &str,
        ) -> impl Future<Output = Result<String, ErrorClienteSocial>> + Send {
            self.gastos_recibidos.lock().unwrap().push((
                grupo_id.to_string(),
                cuerpo.to_string(),
                clave.to_string(),
            ));
            let r = self
                .respuestas_gastos
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(r#"{"id":"e-x"}"#.to_string()));
            ready(r)
        }
    }

    fn sin_conexion() -> ErrorClienteSocial {
        ErrorClienteSocial::SinConexion
    }

    fn rechazo(estado: u16, mensaje: &str) -> ErrorClienteSocial {
        ErrorClienteSocial::Rechazada {
            estado,
            codigo: "x".to_string(),
            mensaje: mensaje.to_string(),
            campo: None,
        }
    }

    fn con_sesion() -> AlmacenSesionMemoria {
        AlmacenSesionMemoria::con_sesion(SesionGuardada {
            token: "token-ana".to_string(),
            vence_en: VENCE.to_string(),
            usuario: UsuarioSocial {
                id: "u-1".to_string(),
                nombre_usuario: "ana".to_string(),
                nombre_visible: "Ana".to_string(),
                correo: "ana@ejemplo.com".to_string(),
                fecha_alta: AHORA.to_string(),
            },
        })
    }

    fn parte(id: &str, posicion: i64, grupo: &str) -> CambioRemoto {
        CambioRemoto {
            id: id.to_string(),
            posicion,
            tipo: "ParteDeGastoDeGrupo".to_string(),
            datos: json!({ "grupo_id": grupo, "grupo_nombre": "Viaje", "gasto_id": format!("e-{id}"),
                           "concepto": "Cena", "fecha": "2026-11-21", "moneda": "USD",
                           "monto": "33.33", "con_residuo": false }),
        }
    }

    fn lote(eventos: Vec<CambioRemoto>, cursor: i64, hay_mas: bool) -> LoteRemoto {
        LoteRemoto {
            eventos,
            cursor,
            hay_mas,
        }
    }

    fn cuerpo(concepto: &str) -> Value {
        json!({ "concepto": concepto, "monto": "30.00", "fecha": "2026-11-21", "pagador": "ana",
                "regla": { "tipo": "iguales", "participantes": [{ "usuario": "ana" }] } })
    }

    type Libro = infraestructura::sqlite_eventos::AlmacenEventosSqlite;

    /// Todo lo que necesita un `Sincronizador` en una prueba: SQLite real
    /// en un archivo temporal, con el libro dentro de un `Mutex` igual que
    /// en `Servicios`.
    struct Escenario {
        servidor: ServidorFalso,
        sesion: AlmacenSesionMemoria,
        reloj: RelojFalso,
        libro: Mutex<Libro>,
        base: BaseSincronizacion,
        generador: GeneradorTest,
        dispositivo: DispositivoTest,
        // Al final: borra el archivo cuando ya se cerraron las conexiones.
        _archivo: ArchivoTemporal,
    }

    impl Escenario {
        fn nuevo() -> Self {
            Self::con(con_sesion())
        }

        fn con(sesion: AlmacenSesionMemoria) -> Self {
            let archivo = ArchivoTemporal::nuevo();
            let libro = Libro::abrir(archivo.ruta()).unwrap();
            let base = BaseSincronizacion::abrir(archivo.ruta()).unwrap();
            Self {
                servidor: ServidorFalso::default(),
                sesion,
                reloj: RelojFalso::nuevo(AHORA),
                libro: Mutex::new(libro),
                base,
                generador: GeneradorTest,
                dispositivo: DispositivoTest,
                _archivo: archivo,
            }
        }

        fn sincronizador(
            &self,
        ) -> Sincronizador<
            '_,
            ServidorFalso,
            AlmacenSesionMemoria,
            RelojFalso,
            Libro,
            AplicadorLibro<'_, GeneradorTest, DispositivoTest>,
        > {
            Sincronizador {
                servidor: &self.servidor,
                sesion: &self.sesion,
                reloj: &self.reloj,
                libro: &self.libro,
                base: &self.base,
                aplicador: AplicadorLibro {
                    generador_ids: &self.generador,
                    dispositivo: &self.dispositivo,
                },
            }
        }

        /// Ordenados por id: los de un mismo lote comparten `llegada`, y
        /// SQLite no garantiza su orden entre iguales.
        fn pendientes(&self) -> Vec<String> {
            let mut ids: Vec<String> = self
                .libro
                .lock()
                .unwrap()
                .listar_pendientes()
                .unwrap()
                .into_iter()
                .map(|p| p.origen_id)
                .collect();
            ids.sort();
            ids
        }

        fn cursor(&self) -> i64 {
            self.libro.lock().unwrap().cursor_sincronizacion().unwrap()
        }
    }

    fn esperar<F: Future>(futuro: F) -> F::Output {
        tauri::async_runtime::block_on(futuro)
    }

    // --- Cola -------------------------------------------------------------

    #[test]
    fn con_conexion_el_gasto_se_envia_de_una_vez_con_su_clave() {
        let e = Escenario::nuevo();
        e.servidor
            .al_enviar(Ok(r#"{"id":"e-1","concepto":"Cena"}"#));

        let r = esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();

        assert_eq!(
            r,
            RegistroGasto::Enviado(json!({ "id": "e-1", "concepto": "Cena" }))
        );
        assert_eq!(e.servidor.claves(), vec!["k-1"]);
        assert!(e.base.listar_cola().unwrap().is_empty());
    }

    #[test]
    fn sin_conexion_queda_en_cola_y_al_volver_la_red_se_envia_con_la_misma_clave() {
        let e = Escenario::nuevo();
        e.servidor.al_enviar(Err(sin_conexion()));

        let r = esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();
        assert_eq!(
            r,
            RegistroGasto::EnCola {
                clave_idempotencia: "k-1".to_string()
            }
        );
        assert_eq!(e.base.contar_por_enviar().unwrap(), 1);

        // Vuelve la red.
        let informe = esperar(e.sincronizador().vaciar_cola()).unwrap();

        assert_eq!(informe.detenida_por, None);
        assert_eq!(
            e.servidor.claves(),
            vec!["k-1", "k-1"],
            "la clave no cambia"
        );
        assert_eq!(e.base.contar_por_enviar().unwrap(), 0);
    }

    #[test]
    fn varios_reintentos_sin_conexion_siempre_mandan_la_misma_clave() {
        let e = Escenario::nuevo();
        for _ in 0..4 {
            e.servidor.al_enviar(Err(sin_conexion()));
        }
        e.servidor.al_enviar(Ok(r#"{"id":"e-1"}"#));

        esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();
        for _ in 0..4 {
            esperar(e.sincronizador().vaciar_cola()).unwrap();
        }

        assert_eq!(e.servidor.claves(), vec!["k-1"; 5]);
        let cuerpos: Vec<String> = e.servidor.gastos().into_iter().map(|(_, c, _)| c).collect();
        assert!(
            cuerpos.windows(2).all(|par| par[0] == par[1]),
            "mismos datos cada vez"
        );
        assert_eq!(e.base.contar_por_enviar().unwrap(), 0);
    }

    #[test]
    fn la_clave_ya_procesada_200_cuenta_como_enviada_y_no_se_reenvia() {
        // El primer envío llegó al servidor pero la respuesta se perdió.
        let e = Escenario::nuevo();
        e.servidor.al_enviar(Err(sin_conexion()));
        esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();

        // El reintento: el servidor reconoce la clave y devuelve el mismo gasto (200).
        e.servidor.al_enviar(Ok(r#"{"id":"e-1"}"#));
        let informe = esperar(e.sincronizador().vaciar_cola()).unwrap();
        assert_eq!(
            informe.resultados,
            vec![(
                "k-1".to_string(),
                ResultadoEnvio::Enviado(json!({ "id": "e-1" }))
            )]
        );

        esperar(e.sincronizador().vaciar_cola()).unwrap();
        assert_eq!(e.servidor.claves().len(), 2, "no hay un tercer envío");
    }

    #[test]
    fn se_envian_en_el_orden_en_que_se_encolaron() {
        let e = Escenario::nuevo();
        for (clave, concepto) in [("k-1", "Cena"), ("k-2", "Taxi"), ("k-3", "Hotel")] {
            e.servidor.al_enviar(Err(sin_conexion()));
            esperar(
                e.sincronizador()
                    .registrar_gasto("g-1", &cuerpo(concepto), clave),
            )
            .unwrap();
        }
        // Al registrar k-2 y k-3 se reintentó primero k-1 (sin conexión, se
        // detuvo ahí): el orden se respeta siempre.
        assert_eq!(e.servidor.claves(), vec!["k-1", "k-1", "k-1"]);

        esperar(e.sincronizador().vaciar_cola()).unwrap();

        assert_eq!(&e.servidor.claves()[3..], ["k-1", "k-2", "k-3"]);
    }

    #[test]
    fn un_rechazo_sale_de_la_cola_con_su_motivo_sin_bloquear_a_los_demas() {
        let e = Escenario::nuevo();
        for clave in ["k-1", "k-2", "k-3"] {
            e.servidor.al_enviar(Err(sin_conexion()));
            esperar(
                e.sincronizador()
                    .registrar_gasto("g-1", &cuerpo("Cena"), clave),
            )
            .unwrap();
        }

        e.servidor
            .al_enviar(Ok(r#"{"id":"e-1"}"#))
            .al_enviar(Err(rechazo(403, "Ya no eres miembro de este grupo.")))
            .al_enviar(Ok(r#"{"id":"e-3"}"#));
        let informe = esperar(e.sincronizador().vaciar_cola()).unwrap();

        assert_eq!(informe.detenida_por, None);
        assert_eq!(informe.resultados.len(), 3);
        let cola = e.base.listar_cola().unwrap();
        assert_eq!(cola.len(), 1);
        assert_eq!(cola[0].clave_idempotencia, "k-2");
        assert_eq!(cola[0].estado, EstadoEnCola::Rechazado);
        assert_eq!(
            cola[0].motivo_rechazo.as_deref(),
            Some("Ya no eres miembro de este grupo.")
        );
    }

    #[test]
    fn el_409_por_clave_con_datos_distintos_se_rechaza_con_su_motivo() {
        let e = Escenario::nuevo();
        e.servidor
            .al_enviar(Err(rechazo(409, "La clave ya se usó con otros datos.")));

        let error = esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap_err();

        assert_eq!(
            error,
            Fallo::Rechazado {
                campo: None,
                mensaje: "La clave ya se usó con otros datos.".to_string()
            }
        );
        assert_eq!(
            e.base.listar_cola().unwrap()[0].estado,
            EstadoEnCola::Rechazado
        );
    }

    #[test]
    fn un_error_del_servidor_5xx_no_rechaza_el_gasto_lo_deja_para_despues() {
        let e = Escenario::nuevo();
        e.servidor
            .al_enviar(Err(ErrorClienteSocial::Inesperada("500".to_string())));

        let r = esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();

        assert!(matches!(r, RegistroGasto::EnCola { .. }));
        assert_eq!(e.base.contar_por_enviar().unwrap(), 1);
    }

    #[test]
    fn con_401_se_detiene_olvida_la_sesion_y_el_gasto_sigue_en_cola() {
        let e = Escenario::nuevo();
        e.servidor
            .al_enviar(Err(rechazo(401, "El token de acceso está vencido.")));

        let error = esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap_err();

        assert_eq!(error, Fallo::SesionVencida);
        assert_eq!(e.sesion.leer().unwrap(), None);
        assert_eq!(e.base.contar_por_enviar().unwrap(), 1);
    }

    #[test]
    fn sin_sesion_no_se_encola_ni_se_llama_al_servidor() {
        let e = Escenario::con(AlmacenSesionMemoria::nuevo());

        let error = esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap_err();

        assert_eq!(error, Fallo::SinSesion);
        assert!(e.servidor.gastos().is_empty());
        assert!(e.base.listar_cola().unwrap().is_empty());
    }

    // --- GET /cambios -----------------------------------------------------

    #[test]
    fn pide_en_bucle_mientras_hay_mas_y_guarda_el_ultimo_cursor() {
        let e = Escenario::nuevo();
        e.servidor
            .al_pedir_cambios(Ok(lote(
                vec![parte("c-1", 1, "g-1"), parte("c-2", 2, "g-1")],
                2,
                true,
            )))
            .al_pedir_cambios(Ok(lote(vec![parte("c-3", 3, "g-2")], 3, false)));

        let r = esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(e.servidor.cursores(), vec![0, 2]);
        assert_eq!(e.cursor(), 3);
        assert_eq!(r.pendientes, 3);
        assert_eq!(r.ultima_sincronizacion.as_deref(), Some(AHORA));
        assert_eq!(e.pendientes(), vec!["c-1", "c-2", "c-3"]);
    }

    #[test]
    fn la_siguiente_sincronizacion_sigue_desde_el_cursor_guardado() {
        let e = Escenario::nuevo();
        e.servidor
            .al_pedir_cambios(Ok(lote(vec![parte("c-1", 5, "g-1")], 5, false)));
        esperar(e.sincronizador().sincronizar()).unwrap();

        esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(e.servidor.cursores(), vec![0, 5]);
    }

    #[test]
    fn el_mismo_lote_dos_veces_no_duplica() {
        let e = Escenario::nuevo();
        let mismo = lote(
            vec![parte("c-1", 1, "g-1"), parte("c-2", 2, "g-1")],
            2,
            false,
        );
        e.servidor.al_pedir_cambios(Ok(mismo.clone()));
        esperar(e.sincronizador().sincronizar()).unwrap();

        // El servidor repite el lote (por ejemplo, la respuesta anterior se
        // perdió después de guardarlo).
        e.servidor.al_pedir_cambios(Ok(mismo));
        let r = esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(r.ignorados, 2);
        assert_eq!(e.pendientes(), vec!["c-1", "c-2"]);
    }

    #[test]
    fn con_el_cursor_reiniciado_a_cero_se_vuelve_a_pedir_todo_sin_duplicar() {
        let e = Escenario::nuevo();
        let todo = lote(
            vec![parte("c-1", 1, "g-1"), parte("c-2", 2, "g-2")],
            2,
            false,
        );
        e.servidor.al_pedir_cambios(Ok(todo.clone()));
        esperar(e.sincronizador().sincronizar()).unwrap();

        e.base.reiniciar_cursor().unwrap();
        e.servidor.al_pedir_cambios(Ok(todo));
        let r = esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(e.servidor.cursores(), vec![0, 0]);
        assert_eq!(r.ignorados, 2);
        assert_eq!(r.pendientes, 2);
        assert_eq!(e.cursor(), 2);
    }

    #[test]
    fn si_se_corta_a_mitad_el_cursor_queda_en_el_ultimo_lote_guardado() {
        let e = Escenario::nuevo();
        e.servidor
            .al_pedir_cambios(Ok(lote(vec![parte("c-1", 1, "g-1")], 1, true)))
            .al_pedir_cambios(Err(sin_conexion()));

        let error = esperar(e.sincronizador().sincronizar()).unwrap_err();

        assert_eq!(error, Fallo::SinConexion);
        assert_eq!(e.cursor(), 1, "el primer lote quedó guardado con su cursor");
        assert_eq!(e.pendientes(), vec!["c-1"]);

        // Al volver, se pide desde 1, y si el servidor repite c-1 no se duplica.
        e.servidor.al_pedir_cambios(Ok(lote(
            vec![parte("c-1", 1, "g-1"), parte("c-2", 2, "g-1")],
            2,
            false,
        )));
        let r = esperar(e.sincronizador().sincronizar()).unwrap();
        assert_eq!(e.servidor.cursores(), vec![0, 1, 1]);
        assert_eq!(r.ignorados, 1);
        assert_eq!(e.pendientes(), vec!["c-1", "c-2"]);
    }

    #[test]
    fn los_tipos_desconocidos_se_ignoran_sin_fallar_y_el_cursor_avanza() {
        let e = Escenario::nuevo();
        let raro = CambioRemoto {
            id: "c-9".to_string(),
            posicion: 9,
            tipo: "AlgoDelFuturo".to_string(),
            datos: json!({ "x": 1 }),
        };
        e.servidor
            .al_pedir_cambios(Ok(lote(vec![raro, parte("c-10", 10, "g-1")], 10, false)));

        let r = esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(r.ignorados, 1);
        assert_eq!(e.pendientes(), vec!["c-10"]);
        assert_eq!(e.cursor(), 10);
    }

    #[test]
    fn un_401_en_cambios_se_detiene_con_sesion_vencida() {
        let e = Escenario::nuevo();
        e.servidor
            .al_pedir_cambios(Err(rechazo(401, "El token de acceso está vencido.")));

        let error = esperar(e.sincronizador().sincronizar()).unwrap_err();

        assert_eq!(error, Fallo::SesionVencida);
        assert_eq!(e.sesion.leer().unwrap(), None);
        assert_eq!(e.cursor(), 0);
    }

    #[test]
    fn primero_se_vacia_la_cola_y_despues_se_piden_los_cambios() {
        let e = Escenario::nuevo();
        e.servidor.al_enviar(Err(sin_conexion()));
        esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();

        e.servidor
            .al_enviar(Ok(r#"{"id":"e-1"}"#))
            .al_pedir_cambios(Ok(lote(vec![parte("c-1", 1, "g-1")], 1, false)));
        let r = esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(r.enviados, 1);
        assert_eq!(r.pendientes, 1);
    }

    #[test]
    fn sin_conexion_al_vaciar_la_cola_no_se_piden_cambios() {
        let e = Escenario::nuevo();
        e.servidor.al_enviar(Err(sin_conexion()));
        esperar(
            e.sincronizador()
                .registrar_gasto("g-1", &cuerpo("Cena"), "k-1"),
        )
        .unwrap();

        e.servidor.al_enviar(Err(sin_conexion()));
        let error = esperar(e.sincronizador().sincronizar()).unwrap_err();

        assert_eq!(error, Fallo::SinConexion);
        assert!(e.servidor.cursores().is_empty());
    }

    #[test]
    fn un_lote_vacio_tambien_marca_la_sincronizacion_exitosa() {
        let e = Escenario::nuevo();

        let r = esperar(e.sincronizador().sincronizar()).unwrap();

        assert_eq!(r.ultima_sincronizacion.as_deref(), Some(AHORA));
        assert_eq!(r.aplicados + r.pendientes + r.ignorados, 0);
    }
}
