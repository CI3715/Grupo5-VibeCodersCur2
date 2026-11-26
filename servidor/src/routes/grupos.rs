use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};

use crate::aplicacion::casos_uso::{
    CrearGrupo, ErrorCrearGrupo, ErrorInvitarAGrupo, ErrorListarGrupos, ErrorRegistrarGastoGrupo,
    ErrorResponderInvitacionGrupo, ErrorVerGrupo, GastoGrupoRegistrado, GrupoCreado, GrupoListado,
    InvitacionGrupoListado, InvitarAGrupo, ListarGrupos, RegistrarGastoGrupo,
    ResponderInvitacionGrupo, ResultadoRegistrarGastoGrupo, SolicitudCrearGrupo,
    SolicitudInvitarAGrupo, SolicitudParticipanteGasto, SolicitudRegistrarGastoGrupo,
    SolicitudReglaGasto, SolicitudResponderInvitacionGrupo, VerGrupo,
};

use division::TipoRegla;

use super::{EstadoServidor, autenticacion::UsuarioAutenticado, error::ErrorHttp};

/// Body de POST /grupos.
#[derive(Debug, Deserialize)]
pub struct PeticionCrearGrupo {
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Grupo devuelto por la API.
#[derive(Debug, Serialize)]
pub struct RespuestaGrupo {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
    pub administrador_id: String,
    pub fecha_alta: String,
}

/// Resumen de un grupo aceptado.
#[derive(Debug, Serialize)]
pub struct RespuestaGrupoListado {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Invitación pendiente mostrada en GET /grupos.
#[derive(Debug, Serialize)]
pub struct RespuestaInvitacionGrupo {
    pub grupo_id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Respuesta completa de GET /grupos.
#[derive(Debug, Serialize)]
pub struct RespuestaListadoGrupos {
    pub grupos: Vec<RespuestaGrupoListado>,
    pub invitaciones: Vec<RespuestaInvitacionGrupo>,
}

/// Body de POST /grupos/{id}/miembros.
#[derive(Debug, Deserialize)]
pub struct PeticionInvitarAGrupo {
    pub nombre_usuario: String,
}

/// Respuesta de una invitación creada.
#[derive(Debug, Serialize)]
pub struct RespuestaInvitacionCreada {
    pub grupo_id: String,
    pub usuario_id: String,
    pub nombre_usuario: String,
}

/// Body de POST /grupos/{id}/miembros/yo/respuesta.
#[derive(Debug, Deserialize)]
pub struct PeticionResponderInvitacion {
    pub aceptar: bool,
}

/// Respuesta después de aceptar o rechazar.
#[derive(Debug, Serialize)]
pub struct RespuestaInvitacionRespondida {
    pub grupo_id: String,
    pub usuario_id: String,
    pub aceptada: bool,
}

/// Participante recibido en POST /grupos/{id}/gastos.
#[derive(Debug, Deserialize)]
pub struct PeticionParticipanteGasto {
    pub usuario: String,
    pub valor: Option<String>,
}

/// Regla de división recibida desde HTTP.
///
/// `tipo` se recibe como texto para mantener exactamente
/// el contrato: iguales | porcentajes | montos.
#[derive(Debug, Deserialize)]
pub struct PeticionReglaGasto {
    pub tipo: String,
    pub participantes: Vec<PeticionParticipanteGasto>,
}

/// Body de POST /grupos/{id}/gastos.
#[derive(Debug, Deserialize)]
pub struct PeticionRegistrarGasto {
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub pagador: String,
    pub regla: PeticionReglaGasto,
}

/// Parte definitiva calculada por el servidor.
#[derive(Debug, Serialize)]
pub struct RespuestaParteGasto {
    pub usuario: String,
    pub monto: String,
    pub con_residuo: bool,
}

/// Gasto devuelto después de registrarlo.
#[derive(Debug, Serialize)]
pub struct RespuestaGastoRegistrado {
    pub id: String,
    pub grupo_id: String,
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub pagador: String,
    pub tipo_regla: String,
    pub partes: Vec<RespuestaParteGasto>,
}

/// Datos básicos del grupo en GET /grupos/{id}.
#[derive(Debug, Serialize)]
pub struct RespuestaDetalleGrupo {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Miembro aceptado visible en el grupo.
#[derive(Debug, Serialize)]
pub struct RespuestaMiembroGrupo {
    pub usuario: String,
    pub rol: String,
}

/// Gasto ya existente mostrado dentro del grupo.
#[derive(Debug, Serialize)]
pub struct RespuestaGastoGrupo {
    pub id: String,
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub pagador: String,
    pub tipo_regla: String,
    pub partes: Vec<RespuestaParteGasto>,
}

/// Balance individual.
#[derive(Debug, Serialize)]
pub struct RespuestaBalanceGrupo {
    pub usuario: String,
    pub balance: String,
}

/// Respuesta completa de GET /grupos/{id}.
#[derive(Debug, Serialize)]
pub struct RespuestaVerGrupo {
    pub grupo: RespuestaDetalleGrupo,
    pub miembros: Vec<RespuestaMiembroGrupo>,
    pub gastos: Vec<RespuestaGastoGrupo>,
    pub balances: Vec<RespuestaBalanceGrupo>,
}

/// GET /grupos/{id}
///
/// Solo un miembro aceptado puede obtener esta información.
/// Un usuario ajeno recibe exactamente el mismo 404 que
/// recibiría ante un grupo inexistente.
pub async fn ver_grupo(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Path(grupo_id): Path<String>,
) -> Result<Json<RespuestaVerGrupo>, ErrorHttp> {
    let caso = VerGrupo::nuevo(
        estado.grupos.as_ref(),
        estado.miembros.as_ref(),
        estado.gastos.as_ref(),
        estado.repositorio.as_ref(),
    );

    let resultado = caso
        .ejecutar(&autenticado.usuario_id, &grupo_id)
        .await
        .map_err(mapear_error_ver_grupo)?;

    let grupo = RespuestaDetalleGrupo {
        id: resultado.id,
        nombre: resultado.nombre,
        descripcion: resultado.descripcion,
        moneda: resultado.moneda,
        fecha_actividad: resultado.fecha_actividad,
    };

    let miembros = resultado
        .miembros
        .into_iter()
        .map(|miembro| RespuestaMiembroGrupo {
            usuario: miembro.usuario,

            rol: match miembro.rol {
                crate::aplicacion::puertos::RolMiembro::Administrador => {
                    "administrador".to_string()
                }

                crate::aplicacion::puertos::RolMiembro::Miembro => "miembro".to_string(),
            },
        })
        .collect();

    let gastos = resultado
        .gastos
        .into_iter()
        .map(|gasto| RespuestaGastoGrupo {
            id: gasto.id,
            concepto: gasto.concepto,
            monto: gasto.monto.to_string(),
            fecha: gasto.fecha,
            pagador: gasto.pagador,

            tipo_regla: tipo_regla_a_texto(gasto.tipo_regla).to_string(),

            partes: gasto
                .partes
                .into_iter()
                .map(|parte| RespuestaParteGasto {
                    usuario: parte.usuario,

                    monto: parte.monto.to_string(),

                    con_residuo: parte.con_residuo,
                })
                .collect(),
        })
        .collect();

    let balances = resultado
        .balances
        .into_iter()
        .map(|balance| RespuestaBalanceGrupo {
            usuario: balance.usuario,
            balance: balance.balance.to_string(),
        })
        .collect();

    Ok(Json(RespuestaVerGrupo {
        grupo,
        miembros,
        gastos,
        balances,
    }))
}

/// POST /grupos
///
/// El usuario autenticado se convierte automáticamente
/// en administrador y miembro aceptado.
pub async fn crear_grupo(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Json(peticion): Json<PeticionCrearGrupo>,
) -> Result<(StatusCode, Json<RespuestaGrupo>), ErrorHttp> {
    let caso = CrearGrupo::nuevo(
        estado.grupos.as_ref(),
        estado.miembros.as_ref(),
        estado.reloj.as_ref(),
        estado.generador_ids.as_ref(),
    );

    let resultado = caso
        .ejecutar(
            &autenticado.usuario_id,
            SolicitudCrearGrupo {
                nombre: peticion.nombre,
                descripcion: peticion.descripcion,
                moneda: peticion.moneda,
                fecha_actividad: peticion.fecha_actividad,
            },
        )
        .await
        .map_err(mapear_error_crear_grupo)?;

    Ok((StatusCode::CREATED, Json(RespuestaGrupo::from(resultado))))
}

/// GET /grupos
///
/// Devuelve por separado:
/// - grupos aceptados;
/// - invitaciones todavía pendientes.
pub async fn listar_grupos(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
) -> Result<Json<RespuestaListadoGrupos>, ErrorHttp> {
    let caso = ListarGrupos::nuevo(estado.grupos.as_ref(), estado.miembros.as_ref());

    let resultado = caso
        .ejecutar(&autenticado.usuario_id)
        .await
        .map_err(mapear_error_listar_grupos)?;

    Ok(Json(RespuestaListadoGrupos {
        grupos: resultado
            .grupos
            .into_iter()
            .map(RespuestaGrupoListado::from)
            .collect(),

        invitaciones: resultado
            .invitaciones
            .into_iter()
            .map(RespuestaInvitacionGrupo::from)
            .collect(),
    }))
}

/// POST /grupos/{id}/miembros
///
/// Solo un administrador aceptado puede invitar,
/// y solamente puede invitar a un amigo.
pub async fn invitar_a_grupo(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Path(grupo_id): Path<String>,
    Json(peticion): Json<PeticionInvitarAGrupo>,
) -> Result<(StatusCode, Json<RespuestaInvitacionCreada>), ErrorHttp> {
    let caso = InvitarAGrupo::nuevo(
        estado.grupos.as_ref(),
        estado.miembros.as_ref(),
        estado.amistades.as_ref(),
        estado.repositorio.as_ref(),
    );

    let resultado = caso
        .ejecutar(
            &autenticado.usuario_id,
            &grupo_id,
            SolicitudInvitarAGrupo {
                nombre_usuario: peticion.nombre_usuario,
            },
        )
        .await
        .map_err(mapear_error_invitar_a_grupo)?;

    Ok((
        StatusCode::CREATED,
        Json(RespuestaInvitacionCreada {
            grupo_id: resultado.grupo_id,
            usuario_id: resultado.usuario_id,
            nombre_usuario: resultado.nombre_usuario,
        }),
    ))
}

/// POST /grupos/{id}/miembros/yo/respuesta
///
/// El usuario autenticado solamente puede responder
/// su propia invitación.
pub async fn responder_invitacion_grupo(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Path(grupo_id): Path<String>,
    Json(peticion): Json<PeticionResponderInvitacion>,
) -> Result<Json<RespuestaInvitacionRespondida>, ErrorHttp> {
    let caso = ResponderInvitacionGrupo::nuevo(estado.miembros.as_ref());

    let resultado = caso
        .ejecutar(
            &autenticado.usuario_id,
            &grupo_id,
            SolicitudResponderInvitacionGrupo {
                aceptar: peticion.aceptar,
            },
        )
        .await
        .map_err(mapear_error_responder_invitacion)?;

    Ok(Json(RespuestaInvitacionRespondida {
        grupo_id: resultado.grupo_id,
        usuario_id: resultado.usuario_id,
        aceptada: resultado.aceptada,
    }))
}

/// POST /grupos/{id}/gastos
///
/// El servidor vuelve a calcular la división.
/// Nunca confía en una división calculada por el cliente.
pub async fn registrar_gasto_grupo(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Path(grupo_id): Path<String>,
    headers: HeaderMap,
    Json(peticion): Json<PeticionRegistrarGasto>,
) -> Result<(StatusCode, Json<RespuestaGastoRegistrado>), ErrorHttp> {
    // La aplicación genera esta clave una sola vez y la reutiliza
    // en todos los reintentos de la misma operación.
    let clave_idempotencia = obtener_clave_idempotencia(&headers)?;

    let tipo_regla = parsear_tipo_regla(&peticion.regla.tipo)?;

    let participantes = peticion
        .regla
        .participantes
        .into_iter()
        .map(|participante| SolicitudParticipanteGasto {
            usuario: participante.usuario,
            valor: participante.valor,
        })
        .collect();

    let caso = RegistrarGastoGrupo::nuevo(
        estado.grupos.as_ref(),
        estado.miembros.as_ref(),
        estado.repositorio.as_ref(),
        estado.gastos.as_ref(),
        estado.reloj.as_ref(),
        estado.generador_ids.as_ref(),
    );

    let resultado = caso
        .ejecutar(
            &autenticado.usuario_id,
            &grupo_id,
            clave_idempotencia,
            SolicitudRegistrarGastoGrupo {
                concepto: peticion.concepto,
                monto: peticion.monto,
                fecha: peticion.fecha,
                pagador: peticion.pagador,

                regla: SolicitudReglaGasto {
                    tipo: tipo_regla,
                    participantes,
                },
            },
        )
        .await
        .map_err(mapear_error_registrar_gasto)?;

    let (status, gasto) = mapear_resultado_registrar_gasto(resultado);

    Ok((
        status,
        Json(RespuestaGastoRegistrado {
            id: gasto.id,
            grupo_id: gasto.grupo_id,
            concepto: gasto.concepto,
            monto: gasto.monto.to_string(),
            fecha: gasto.fecha,
            pagador: gasto.pagador,

            tipo_regla: tipo_regla_a_texto(gasto.tipo_regla).to_string(),

            partes: gasto
                .partes
                .into_iter()
                .map(|parte| RespuestaParteGasto {
                    usuario: parte.usuario,

                    monto: parte.monto.to_string(),

                    con_residuo: parte.con_residuo,
                })
                .collect(),
        }),
    ))
}

/// Obtiene la clave que identifica de forma única
/// un intento de registrar un gasto.
///
/// La misma operación debe reutilizar siempre la misma clave.
fn obtener_clave_idempotencia(headers: &HeaderMap) -> Result<&str, ErrorHttp> {
    headers
        .get("Idempotency-Key")
        .and_then(|valor| valor.to_str().ok())
        .map(str::trim)
        .filter(|valor| !valor.is_empty())
        .ok_or_else(|| {
            ErrorHttp::nuevo(
                StatusCode::BAD_REQUEST,
                "idempotency_key_invalida",
                "Se requiere el encabezado Idempotency-Key.",
                None,
            )
        })
}

/// Traduce el resultado idempotente del caso de uso
/// al código HTTP definido por el contrato.
///
/// - gasto nuevo: 201
/// - misma operación ya procesada: 200
fn mapear_resultado_registrar_gasto(
    resultado: ResultadoRegistrarGastoGrupo,
) -> (StatusCode, GastoGrupoRegistrado) {
    match resultado {
        ResultadoRegistrarGastoGrupo::Creado(gasto) => (StatusCode::CREATED, gasto),

        ResultadoRegistrarGastoGrupo::YaProcesado(gasto) => (StatusCode::OK, gasto),
    }
}

// ============================================================
// Conversión de DTOs
// ============================================================

impl From<GrupoCreado> for RespuestaGrupo {
    fn from(grupo: GrupoCreado) -> Self {
        Self {
            id: grupo.id,
            nombre: grupo.nombre,
            descripcion: grupo.descripcion,
            moneda: grupo.moneda,
            fecha_actividad: grupo.fecha_actividad,
            administrador_id: grupo.administrador_id,
            fecha_alta: grupo.fecha_alta,
        }
    }
}

impl From<GrupoListado> for RespuestaGrupoListado {
    fn from(grupo: GrupoListado) -> Self {
        Self {
            id: grupo.id,
            nombre: grupo.nombre,
            descripcion: grupo.descripcion,
            moneda: grupo.moneda,
            fecha_actividad: grupo.fecha_actividad,
        }
    }
}

impl From<InvitacionGrupoListado> for RespuestaInvitacionGrupo {
    fn from(invitacion: InvitacionGrupoListado) -> Self {
        Self {
            grupo_id: invitacion.grupo_id,
            nombre: invitacion.nombre,
            descripcion: invitacion.descripcion,
            moneda: invitacion.moneda,
            fecha_actividad: invitacion.fecha_actividad,
        }
    }
}

// ============================================================
// Mapeo de errores HTTP
// ============================================================

fn mapear_error_crear_grupo(error: ErrorCrearGrupo) -> ErrorHttp {
    match error {
        ErrorCrearGrupo::NombreVacio | ErrorCrearGrupo::MonedaInvalida => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "datos_invalidos",
            error.to_string(),
            error.campo(),
        ),

        ErrorCrearGrupo::RepositorioGrupos(_) | ErrorCrearGrupo::RepositorioMiembros(_) => {
            ErrorHttp::interno()
        }
    }
}

fn mapear_error_listar_grupos(error: ErrorListarGrupos) -> ErrorHttp {
    match error {
        ErrorListarGrupos::RepositorioGrupos(_) | ErrorListarGrupos::RepositorioMiembros(_) => {
            ErrorHttp::interno()
        }
    }
}

fn mapear_error_invitar_a_grupo(error: ErrorInvitarAGrupo) -> ErrorHttp {
    match error {
        // Grupo inexistente y usuario ajeno deben recibir
        // exactamente la misma respuesta.
        ErrorInvitarAGrupo::GrupoNoEncontrado => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "grupo_no_encontrado",
            "Grupo no encontrado.",
            None,
        ),

        ErrorInvitarAGrupo::NoAdministrador => ErrorHttp::nuevo(
            StatusCode::FORBIDDEN,
            "accion_no_permitida",
            error.to_string(),
            None,
        ),

        ErrorInvitarAGrupo::UsuarioNoEncontrado => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "usuario_no_encontrado",
            "Usuario no encontrado.",
            Some("nombre_usuario"),
        ),

        ErrorInvitarAGrupo::NoEsAmigo => ErrorHttp::nuevo(
            StatusCode::FORBIDDEN,
            "accion_no_permitida",
            error.to_string(),
            Some("nombre_usuario"),
        ),

        ErrorInvitarAGrupo::YaEsMiembro => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "miembro_duplicado",
            error.to_string(),
            Some("nombre_usuario"),
        ),

        ErrorInvitarAGrupo::RepositorioUsuarios(_)
        | ErrorInvitarAGrupo::RepositorioAmistades(_)
        | ErrorInvitarAGrupo::RepositorioGrupos(_)
        | ErrorInvitarAGrupo::RepositorioMiembros(_) => ErrorHttp::interno(),
    }
}

fn mapear_error_responder_invitacion(error: ErrorResponderInvitacionGrupo) -> ErrorHttp {
    match error {
        ErrorResponderInvitacionGrupo::InvitacionNoEncontrada => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "invitacion_no_encontrada",
            "Invitación de grupo no encontrada.",
            None,
        ),

        ErrorResponderInvitacionGrupo::InvitacionYaRespondida => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "invitacion_ya_respondida",
            "La invitación al grupo ya fue respondida.",
            None,
        ),

        ErrorResponderInvitacionGrupo::Repositorio(_) => ErrorHttp::interno(),
    }
}

/// Convierte el texto del contrato HTTP al enum
/// compartido del crate `division`.
fn parsear_tipo_regla(tipo: &str) -> Result<TipoRegla, ErrorHttp> {
    match tipo {
        "iguales" => Ok(TipoRegla::Iguales),

        "porcentajes" => Ok(TipoRegla::Porcentajes),

        "montos" => Ok(TipoRegla::Montos),

        _ => Err(ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "datos_invalidos",
            "El tipo de regla no es válido.",
            Some("regla"),
        )),
    }
}

/// Convierte nuevamente el enum interno al contrato HTTP.
fn tipo_regla_a_texto(tipo: TipoRegla) -> &'static str {
    match tipo {
        TipoRegla::Iguales => "iguales",
        TipoRegla::Porcentajes => "porcentajes",
        TipoRegla::Montos => "montos",
    }
}

fn mapear_error_registrar_gasto(error: ErrorRegistrarGastoGrupo) -> ErrorHttp {
    match error {
        ErrorRegistrarGastoGrupo::GrupoNoEncontrado => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "grupo_no_encontrado",
            "Grupo no encontrado.",
            None,
        ),

        ErrorRegistrarGastoGrupo::ConceptoVacio
        | ErrorRegistrarGastoGrupo::FechaVacia
        | ErrorRegistrarGastoGrupo::MontoInvalido
        | ErrorRegistrarGastoGrupo::PagadorInvalido
        | ErrorRegistrarGastoGrupo::ParticipanteInvalido => {
            let campo = error.campo();

            ErrorHttp::nuevo(
                StatusCode::BAD_REQUEST,
                "datos_invalidos",
                error.to_string(),
                campo,
            )
        }

        ErrorRegistrarGastoGrupo::Division(error_division) => {
            // Conservamos exactamente el contrato producido
            // por el crate compartido de división.
            //
            // Ejemplos:
            // monto_invalido -> campo "monto"
            // porcentajes_no_suman -> campo "regla"
            // montos_no_suman -> campo "regla"
            ErrorHttp::nuevo(
                StatusCode::BAD_REQUEST,
                error_division.codigo(),
                error_division.mensaje(),
                Some(error_division.campo()),
            )
        }

        ErrorRegistrarGastoGrupo::RepositorioUsuarios(_)
        | ErrorRegistrarGastoGrupo::RepositorioGrupos(_)
        | ErrorRegistrarGastoGrupo::RepositorioMiembros(_)
        | ErrorRegistrarGastoGrupo::RepositorioGastos(_) => ErrorHttp::interno(),

        ErrorRegistrarGastoGrupo::ClaveIdempotenciaInvalida => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "idempotency_key_invalida",
            "Se requiere una clave de idempotencia válida.",
            None,
        ),

        ErrorRegistrarGastoGrupo::ClaveConDatosDistintos => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "idempotency_key_reutilizada",
            "La clave de idempotencia ya fue usada con datos distintos.",
            None,
        ),

        ErrorRegistrarGastoGrupo::RepositorioGastosIdempotente => ErrorHttp::interno(),
    }
}

fn mapear_error_ver_grupo(error: ErrorVerGrupo) -> ErrorHttp {
    match error {
        ErrorVerGrupo::GrupoNoEncontrado => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "grupo_no_encontrado",
            "Grupo no encontrado.",
            None,
        ),

        ErrorVerGrupo::DatosInconsistentes
        | ErrorVerGrupo::RepositorioUsuarios(_)
        | ErrorVerGrupo::RepositorioGrupos(_)
        | ErrorVerGrupo::RepositorioMiembros(_)
        | ErrorVerGrupo::RepositorioGastos(_) => ErrorHttp::interno(),
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::to_bytes, response::IntoResponse};
    use division::{Participante, Regla, TipoRegla, dividir};
    use rust_decimal::Decimal;
    use serde_json::Value;

    use super::*;

    /// Verifica el ejemplo obligatorio:
    ///
    /// 50 + 25 + 20 = 95
    ///
    /// Debe conservar exactamente el error producido
    /// por el crate `division`.
    #[tokio::test]
    async fn porcentajes_que_suman_95_devuelven_error_exacto() {
        let regla = Regla {
            tipo: TipoRegla::Porcentajes,

            participantes: vec![
                Participante {
                    usuario: "ana".to_string(),
                    valor: Some(Decimal::new(5000, 2)),
                },
                Participante {
                    usuario: "beto".to_string(),
                    valor: Some(Decimal::new(2500, 2)),
                },
                Participante {
                    usuario: "carla".to_string(),
                    valor: Some(Decimal::new(2000, 2)),
                },
            ],
        };

        let error_division = dividir(Decimal::new(10_000, 2), &regla).unwrap_err();

        let respuesta =
            mapear_error_registrar_gasto(ErrorRegistrarGastoGrupo::Division(error_division))
                .into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "porcentajes_no_suman");

        assert_eq!(json["mensaje"], "Los porcentajes suman 95; faltan 5");

        assert_eq!(json["campo"], "regla");
    }

    /// Tanto GET /grupos/{id} como
    /// POST /grupos/{id}/gastos deben ocultar
    /// la existencia del grupo con el mismo 404.
    #[tokio::test]
    async fn rutas_de_grupo_usan_el_mismo_404() {
        let respuesta_ver =
            mapear_error_ver_grupo(ErrorVerGrupo::GrupoNoEncontrado).into_response();

        let respuesta_gasto =
            mapear_error_registrar_gasto(ErrorRegistrarGastoGrupo::GrupoNoEncontrado)
                .into_response();

        assert_eq!(respuesta_ver.status(), StatusCode::NOT_FOUND);

        assert_eq!(respuesta_gasto.status(), StatusCode::NOT_FOUND);

        let cuerpo_ver = to_bytes(respuesta_ver.into_body(), usize::MAX)
            .await
            .unwrap();

        let cuerpo_gasto = to_bytes(respuesta_gasto.into_body(), usize::MAX)
            .await
            .unwrap();

        // No solamente coincide el status:
        // el cuerpo tampoco revela diferencias.
        assert_eq!(cuerpo_ver, cuerpo_gasto);

        let json: Value = serde_json::from_slice(&cuerpo_ver).unwrap();

        assert_eq!(json["codigo"], "grupo_no_encontrado");

        assert_eq!(json["mensaje"], "Grupo no encontrado.");

        assert!(json.get("campo").is_none());
    }

    #[test]
    fn idempotency_key_valida_se_acepta() {
        let mut headers = HeaderMap::new();

        headers.insert("Idempotency-Key", "clave-gasto-123".parse().unwrap());

        let clave = obtener_clave_idempotencia(&headers).unwrap();

        assert_eq!(clave, "clave-gasto-123");
    }

    #[tokio::test]
    async fn idempotency_key_ausente_devuelve_400() {
        let headers = HeaderMap::new();

        let error = obtener_clave_idempotencia(&headers).unwrap_err();

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "idempotency_key_invalida");
    }

    #[tokio::test]
    async fn idempotency_key_vacia_devuelve_400() {
        let mut headers = HeaderMap::new();

        headers.insert("Idempotency-Key", "   ".parse().unwrap());

        let error = obtener_clave_idempotencia(&headers).unwrap_err();

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "idempotency_key_invalida");
    }

    #[tokio::test]
    async fn misma_clave_con_datos_distintos_devuelve_409() {
        let error = mapear_error_registrar_gasto(ErrorRegistrarGastoGrupo::ClaveConDatosDistintos);

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::CONFLICT);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "idempotency_key_reutilizada");
    }

    /// Construye un gasto mínimo para probar únicamente
    /// la traducción del resultado idempotente a HTTP.
    fn gasto_registrado_de_prueba() -> GastoGrupoRegistrado {
        GastoGrupoRegistrado {
            id: "gasto-1".to_string(),
            grupo_id: "grupo-1".to_string(),
            concepto: "Hotel".to_string(),

            monto: Decimal::new(10_000, 2),

            fecha: "2026-11-22".to_string(),

            pagador: "ana".to_string(),

            tipo_regla: TipoRegla::Iguales,

            partes: Vec::new(),
        }
    }

    #[test]
    fn gasto_nuevo_devuelve_201() {
        let resultado = ResultadoRegistrarGastoGrupo::Creado(gasto_registrado_de_prueba());

        let (status, gasto) = mapear_resultado_registrar_gasto(resultado);

        assert_eq!(status, StatusCode::CREATED);

        assert_eq!(gasto.id, "gasto-1");
    }

    #[test]
    fn gasto_ya_procesado_devuelve_200() {
        let resultado = ResultadoRegistrarGastoGrupo::YaProcesado(gasto_registrado_de_prueba());

        let (status, gasto) = mapear_resultado_registrar_gasto(resultado);

        assert_eq!(status, StatusCode::OK);

        // El reintento debe devolver el gasto
        // que ya había sido procesado.
        assert_eq!(gasto.id, "gasto-1");
    }
}
