use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use crate::aplicacion::casos_uso::{
    CrearGrupo, ErrorCrearGrupo, ErrorInvitarAGrupo, ErrorListarGrupos,
    ErrorResponderInvitacionGrupo, GrupoCreado, GrupoListado, InvitacionGrupoListado,
    InvitarAGrupo, ListarGrupos, ResponderInvitacionGrupo, SolicitudCrearGrupo,
    SolicitudInvitarAGrupo, SolicitudResponderInvitacionGrupo,
};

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
