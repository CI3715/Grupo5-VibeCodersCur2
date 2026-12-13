//! Lógica de los comandos de sincronización y la cola (Entrega 7), separada
//! de los `#[tauri::command]` en `mod.rs` para poder probarla sin el runtime
//! de Tauri.

use aplicacion::casos_uso::{
    ElegirCuentaDeGrupo, ErrorElegirCuentaGrupo, ErrorObtenerCuentaGrupo, ObtenerCuentaDeGrupo,
};
use aplicacion::puertos::Reloj;
use serde::Serialize;
use serde_json::{Value, json};

use crate::commands::sesion::ErrorSesionDto;
use crate::commands::social::{ReglaDto, previsualizar_division_en};
use crate::composicion::Servicios;
use crate::sincronizacion::base_sqlite::GastoEnCola;
use crate::sincronizacion::orquestador::{Fallo, ResultadoSincronizacion};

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

pub(crate) fn error_elegir_cuenta<E: std::fmt::Debug>(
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

pub(crate) fn local(e: impl std::fmt::Debug) -> ErrorSincronizacionDto {
    log::error!("{e:?}");
    ErrorSincronizacionDto::Mensaje {
        mensaje: ERROR_LOCAL.to_string(),
    }
}

// --- Lógica de los comandos --------------------------------------------------

pub(crate) fn elegir_cuenta_grupo_en(
    servicios: &Servicios,
    grupo_id: &str,
    moneda_grupo: &str,
    cuenta_id: &str,
) -> Result<CuentaGrupoElegidaDto, ErrorSincronizacionDto> {
    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|_| local("libro bloqueado"))?;
    let ahora = servicios.reloj.ahora();
    let resultado = ElegirCuentaDeGrupo::ejecutar(
        &mut *almacen,
        grupo_id,
        moneda_grupo,
        cuenta_id,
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

pub(crate) fn obtener_cuenta_grupo_en(
    servicios: &Servicios,
    grupo_id: &str,
) -> Result<Option<String>, ErrorSincronizacionDto> {
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|_| local("libro bloqueado"))?;
    ObtenerCuentaDeGrupo::ejecutar(&*almacen, grupo_id).map_err(|error| match error {
        ErrorObtenerCuentaGrupo::GrupoInvalido => ErrorSincronizacionDto::Mensaje {
            mensaje: "El grupo es obligatorio.".to_string(),
        },
        ErrorObtenerCuentaGrupo::Almacen(error) => local(error),
    })
}

pub(crate) fn estado_sincronizacion_en(
    servicios: &Servicios,
    sincronizacion: &crate::sincronizacion::ServiciosSincronizacion,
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

pub(crate) fn listar_pendientes_en(
    servicios: &Servicios,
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

pub(crate) fn listar_cola_en(
    sincronizacion: &crate::sincronizacion::ServiciosSincronizacion,
) -> Result<Vec<GastoEnCola>, ErrorSincronizacionDto> {
    sincronizacion.base.listar_cola().map_err(local)
}

pub(crate) fn reiniciar_cursor_en(
    sincronizacion: &crate::sincronizacion::ServiciosSincronizacion,
) -> Result<(), ErrorSincronizacionDto> {
    log::warn!("Cursor de sincronización reiniciado a 0 (comando de demo)");
    sincronizacion.base.reiniciar_cursor().map_err(local)
}

/// Valida igual que la Entrega 6 y arma el cuerpo de `POST /grupos/{id}/gastos`.
pub(crate) fn cuerpo_gasto(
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
    previsualizar_division_en(monto.to_string(), regla.clone())?;

    Ok(json!({
        "concepto": concepto,
        "monto": monto.trim(),
        "fecha": fecha.trim(),
        "pagador": pagador.trim(),
        "regla": regla,
    }))
}

pub(crate) fn respuesta_en_cola(grupo_id: &str, clave: &str, cuerpo: &Value) -> Value {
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
