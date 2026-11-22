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
use aplicacion::{
    casos_uso::{
        ElegirCuentaDeGrupo, ErrorElegirCuentaGrupo, ErrorObtenerCuentaGrupo, ObtenerCuentaDeGrupo,
    },
    puertos::{GeneradorIds, Reloj},
};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::ipc::Invoke;
use tauri::{AppHandle, Runtime, State, Wry};

use super::sesion::ErrorSesionDto;
use super::social::{ReglaDto, previsualizar_division};
use crate::composicion::{Servicios, ServiciosSesion};
use crate::sincronizacion::base_sqlite::GastoEnCola;
use crate::sincronizacion::orquestador::{Fallo, RegistroGasto, ResultadoSincronizacion};
use crate::sincronizacion::{ServiciosSincronizacion, sincronizador, sincronizar_en_segundo_plano};

const ERROR_LOCAL: &str = "No se pudo leer el estado de sincronización de este dispositivo.";
const ERROR_SINCRONIZAR: &str = "No se pudo sincronizar. Intenta de nuevo más tarde.";

// --- DTOs ------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ResultadoSincronizacionDto {
    pub aplicados: u32,
    pub pendientes: u32,
    pub ignorados: u32,
    pub ultima_sincronizacion: Option<String>,
    /// Gastos de la cola que salieron en esta sincronización.
    pub enviados: u32,
    /// Gastos de la cola que el servidor rechazó en esta sincronización.
    pub rechazados: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct CuentaGrupoElegidaDto {
    pub cuenta_id: String,
    pub aplicados: u32,
}

impl From<ResultadoSincronizacion> for ResultadoSincronizacionDto {
    fn from(r: ResultadoSincronizacion) -> Self {
        Self {
            aplicados: r.aplicados,
            pendientes: r.pendientes,
            ignorados: r.ignorados,
            ultima_sincronizacion: r.ultima_sincronizacion,
            enviados: r.enviados,
            rechazados: r.rechazados,
        }
    }
}

/// Guarda la cuenta elegida localmente y aplica los gastos pendientes de ese grupo.
#[tauri::command(rename_all = "snake_case")]
pub fn elegir_cuenta_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
    moneda_grupo: String,
    cuenta_id: String,
) -> Result<CuentaGrupoElegidaDto, ErrorSincronizacionDto> {
    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|_| local("libro bloqueado"))?;
    let ahora = servicios.reloj.ahora();
    let resultado = ElegirCuentaDeGrupo::ejecutar(
        &mut *almacen,
        &grupo_id,
        &moneda_grupo,
        &cuenta_id,
        &ahora,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .map_err(error_elegir_cuenta)?;
    Ok(CuentaGrupoElegidaDto {
        cuenta_id: resultado.cuenta_id,
        aplicados: resultado.aplicados,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn obtener_cuenta_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
) -> Result<Option<String>, ErrorSincronizacionDto> {
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|_| local("libro bloqueado"))?;
    ObtenerCuentaDeGrupo::ejecutar(&*almacen, &grupo_id).map_err(|error| match error {
        ErrorObtenerCuentaGrupo::GrupoInvalido => ErrorSincronizacionDto::Mensaje {
            mensaje: "El grupo es obligatorio.".to_string(),
        },
        ErrorObtenerCuentaGrupo::Almacen(error) => local(error),
    })
}

/// `{ sesion_vencida: true }`, `{ sin_conexion: true }`,
/// `{ sin_sesion: true }` o `{ mensaje }`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(untagged)]
pub enum ErrorSincronizacionDto {
    SesionVencida { sesion_vencida: bool },
    SinConexion { sin_conexion: bool },
    SinSesion { sin_sesion: bool },
    Mensaje { mensaje: String },
}

fn error_elegir_cuenta<E: std::fmt::Debug>(
    error: ErrorElegirCuentaGrupo<E>,
) -> ErrorSincronizacionDto {
    let mensaje = match error {
        ErrorElegirCuentaGrupo::GrupoInvalido => "El grupo es obligatorio.",
        ErrorElegirCuentaGrupo::MonedaGrupoInvalida => "La moneda del grupo no es válida.",
        ErrorElegirCuentaGrupo::CuentaNoExiste => "La cuenta no existe o no está activa.",
        ErrorElegirCuentaGrupo::MonedaIncompatible => {
            "La cuenta debe tener la misma moneda del grupo."
        }
        ErrorElegirCuentaGrupo::PendienteInvalido => {
            "No se pudo interpretar un gasto pendiente de este grupo."
        }
        ErrorElegirCuentaGrupo::MonedaPendienteIncompatible => {
            "Un gasto pendiente tiene una moneda distinta a la de la cuenta."
        }
        ErrorElegirCuentaGrupo::Cuenta(error) => return local(error),
        ErrorElegirCuentaGrupo::Movimiento(error) => return local(error),
        ErrorElegirCuentaGrupo::Monto(error) => return local(error),
        ErrorElegirCuentaGrupo::Almacen(error) => return local(error),
    };
    ErrorSincronizacionDto::Mensaje {
        mensaje: mensaje.to_string(),
    }
}

impl From<Fallo> for ErrorSincronizacionDto {
    fn from(fallo: Fallo) -> Self {
        match fallo {
            Fallo::SesionVencida => Self::SesionVencida {
                sesion_vencida: true,
            },
            Fallo::SinConexion => Self::SinConexion { sin_conexion: true },
            Fallo::SinSesion => Self::SinSesion { sin_sesion: true },
            Fallo::Rechazado { mensaje, .. } => Self::Mensaje { mensaje },
            Fallo::Interno(detalle) => {
                log::error!("Sincronización: {detalle}");
                Self::Mensaje {
                    mensaje: ERROR_SINCRONIZAR.to_string(),
                }
            }
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct EstadoSincronizacionDto {
    pub ultima_sincronizacion: Option<String>,
    /// Partes de gasto de grupo que esperan que el usuario elija cuenta.
    pub pendientes: u32,
    /// Gastos "pendiente de envío".
    pub en_cola: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct PendienteDto {
    pub origen_id: String,
    pub grupo_id: String,
    /// Tal como llegó del servidor: grupo_nombre, concepto, fecha, moneda,
    /// monto, con_residuo...
    pub datos: Value,
    pub llegada: String,
}

fn local(e: impl std::fmt::Debug) -> ErrorSincronizacionDto {
    log::error!("{e:?}");
    ErrorSincronizacionDto::Mensaje {
        mensaje: ERROR_LOCAL.to_string(),
    }
}

// --- Comandos --------------------------------------------------------------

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
    let pendientes = {
        let libro = servicios
            .almacen
            .lock()
            .map_err(|_| local("libro bloqueado"))?;
        libro.listar_pendientes().map_err(local)?.len() as u32
    };
    Ok(EstadoSincronizacionDto {
        ultima_sincronizacion: sincronizacion.base.ultima_sincronizacion().map_err(local)?,
        pendientes,
        en_cola: sincronizacion.base.contar_por_enviar().map_err(local)? as u32,
    })
}

#[tauri::command]
pub fn listar_pendientes(
    servicios: State<'_, Servicios>,
) -> Result<Vec<PendienteDto>, ErrorSincronizacionDto> {
    let libro = servicios
        .almacen
        .lock()
        .map_err(|_| local("libro bloqueado"))?;
    Ok(libro
        .listar_pendientes()
        .map_err(local)?
        .into_iter()
        .map(|p| PendienteDto {
            datos: serde_json::from_str(&p.datos).unwrap_or(Value::String(p.datos)),
            origen_id: p.origen_id,
            grupo_id: p.grupo_id,
            llegada: p.llegada,
        })
        .collect())
}

/// `[{ orden, clave_idempotencia, grupo_id, cuerpo, estado, motivo_rechazo,
/// creado_en, actualizado_en }]`, donde `estado` es `"pendiente"` (pendiente
/// de envío) o `"rechazado"` (con `motivo_rechazo`). `cuerpo` es el gasto tal
/// como se enviará: concepto, monto, fecha, pagador y regla.
#[tauri::command]
pub fn listar_cola(
    sincronizacion: State<'_, ServiciosSincronizacion>,
) -> Result<Vec<GastoEnCola>, ErrorSincronizacionDto> {
    sincronizacion.base.listar_cola().map_err(local)
}

/// Solo para la demo: vuelve el cursor a 0. La siguiente sincronización
/// pide todo otra vez y el `origen_id` evita que algo se duplique.
#[tauri::command]
pub fn reiniciar_cursor(
    sincronizacion: State<'_, ServiciosSincronizacion>,
) -> Result<(), ErrorSincronizacionDto> {
    log::warn!("Cursor de sincronización reiniciado a 0 (comando de demo)");
    sincronizacion.base.reiniciar_cursor().map_err(local)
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
    let cuerpo = cuerpo_gasto(&concepto, &monto, &fecha, &pagador, regla)?;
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
            Ok(respuesta_en_cola(&grupo_id, &clave_idempotencia, &cuerpo))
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

/// Valida igual que la Entrega 6 y arma el cuerpo de `POST /grupos/{id}/gastos`.
fn cuerpo_gasto(
    concepto: &str,
    monto: &str,
    fecha: &str,
    pagador: &str,
    regla: ReglaDto,
) -> Result<Value, ErrorSesionDto> {
    let concepto = concepto.trim();
    if concepto.is_empty() {
        return Err(campo("concepto", "Escribe el concepto del gasto."));
    }
    if pagador.trim().is_empty() {
        return Err(campo("pagador", "Elige quién pagó."));
    }
    // Misma validación que el servidor, antes de encolar: un gasto que no
    // cuadra nunca entra a la cola.
    previsualizar_division(monto.to_string(), regla.clone())?;

    Ok(json!({
        "concepto": concepto,
        "monto": monto.trim(),
        "fecha": fecha.trim(),
        "pagador": pagador.trim(),
        "regla": regla,
    }))
}

fn respuesta_en_cola(grupo_id: &str, clave: &str, cuerpo: &Value) -> Value {
    let mut respuesta = cuerpo.clone();
    respuesta["pendiente_de_envio"] = json!(true);
    respuesta["clave_idempotencia"] = json!(clave);
    respuesta["grupo_id"] = json!(grupo_id);
    respuesta
}

fn campo(campo: &str, mensaje: &str) -> ErrorSesionDto {
    ErrorSesionDto::Mensaje {
        campo: Some(campo.to_string()),
        mensaje: mensaje.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::social::ParticipanteDto;

    fn iguales(usuarios: &[&str]) -> ReglaDto {
        ReglaDto {
            tipo: "iguales".to_string(),
            participantes: usuarios
                .iter()
                .map(|u| ParticipanteDto {
                    usuario: u.to_string(),
                    valor: None,
                })
                .collect(),
        }
    }

    #[test]
    fn el_cuerpo_es_el_mismo_contrato_de_la_entrega_6() {
        let cuerpo = cuerpo_gasto(
            " Cena ",
            "100.00",
            "2026-11-11",
            "ana",
            iguales(&["ana", "beto"]),
        )
        .unwrap();

        assert_eq!(
            cuerpo,
            json!({
                "concepto": "Cena", "monto": "100.00", "fecha": "2026-11-11", "pagador": "ana",
                "regla": { "tipo": "iguales", "participantes": [{ "usuario": "ana" }, { "usuario": "beto" }] }
            })
        );
    }

    #[test]
    fn un_gasto_que_no_cuadra_no_llega_a_la_cola() {
        let porcentajes = ReglaDto {
            tipo: "porcentajes".to_string(),
            participantes: vec![
                ParticipanteDto {
                    usuario: "ana".into(),
                    valor: Some("50".into()),
                },
                ParticipanteDto {
                    usuario: "beto".into(),
                    valor: Some("45".into()),
                },
            ],
        };

        let error = cuerpo_gasto("Cena", "100.00", "2026-11-11", "ana", porcentajes).unwrap_err();

        assert_eq!(
            serde_json::to_value(error).unwrap(),
            json!({ "campo": "regla", "mensaje": "Los porcentajes suman 95; faltan 5" })
        );
        assert!(cuerpo_gasto(" ", "1.00", "2026-11-11", "ana", iguales(&["ana"])).is_err());
        assert!(cuerpo_gasto("Cena", "1.00", "2026-11-11", " ", iguales(&["ana"])).is_err());
    }

    #[test]
    fn en_cola_devuelve_el_gasto_marcado_pendiente_de_envio() {
        let cuerpo = json!({ "concepto": "Cena", "monto": "10.00" });

        let respuesta = respuesta_en_cola("g-1", "k-1", &cuerpo);

        assert_eq!(
            respuesta,
            json!({ "concepto": "Cena", "monto": "10.00", "pendiente_de_envio": true,
                    "clave_idempotencia": "k-1", "grupo_id": "g-1" })
        );
    }

    #[test]
    fn los_errores_tienen_la_forma_del_contrato() {
        let forma = |f: Fallo| serde_json::to_value(ErrorSincronizacionDto::from(f)).unwrap();

        assert_eq!(
            forma(Fallo::SesionVencida),
            json!({ "sesion_vencida": true })
        );
        assert_eq!(forma(Fallo::SinConexion), json!({ "sin_conexion": true }));
        assert_eq!(forma(Fallo::SinSesion), json!({ "sin_sesion": true }));
        assert_eq!(
            forma(Fallo::Interno("detalle técnico".into())),
            json!({ "mensaje": ERROR_SINCRONIZAR })
        );
    }

    #[test]
    fn el_resultado_tiene_la_forma_del_contrato() {
        let dto = ResultadoSincronizacionDto::from(ResultadoSincronizacion {
            aplicados: 2,
            pendientes: 1,
            ignorados: 3,
            ultima_sincronizacion: Some("2026-11-21T12:00:00Z".into()),
            enviados: 1,
            rechazados: 0,
        });

        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({ "aplicados": 2, "pendientes": 1, "ignorados": 3,
                    "ultima_sincronizacion": "2026-11-21T12:00:00Z",
                    "enviados": 1, "rechazados": 0 })
        );
    }
}
