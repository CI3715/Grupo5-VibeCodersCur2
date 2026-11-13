use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use crate::{
    aplicacion::{
        casos_uso::{
            BuscarUsuario, EliminarAmistad, ErrorBuscarUsuario, ErrorEliminarAmistad,
            ErrorInvitarAmistad, ErrorListarAmistades, ErrorResponderInvitacionAmistad,
            InvitacionAmistadCreada, InvitacionAmistadRespondida, InvitarAmistad, ListadoAmistades,
            ListarAmistades, RelacionAmistad, ResponderInvitacionAmistad,
            SolicitudResponderInvitacionAmistad, UsuarioEncontrado,
        },
        puertos::EstadoAmistad,
    },
    routes::{EstadoServidor, autenticacion::UsuarioAutenticado, error::ErrorHttp},
};

#[derive(Debug, Deserialize)]
pub struct ParametrosBuscarUsuario {
    pub usuario: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct RespuestaUsuarioEncontrado {
    pub nombre_usuario: String,
    pub nombre_visible: String,
}

impl From<UsuarioEncontrado> for RespuestaUsuarioEncontrado {
    fn from(usuario: UsuarioEncontrado) -> Self {
        Self {
            nombre_usuario: usuario.nombre_usuario,
            nombre_visible: usuario.nombre_visible,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct PeticionInvitarAmistad {
    pub nombre_usuario: String,
}

#[derive(Debug, Serialize)]
pub struct RespuestaInvitacionAmistad {
    pub amistad_id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub fecha_alta: String,
}

impl From<InvitacionAmistadCreada> for RespuestaInvitacionAmistad {
    fn from(invitacion: InvitacionAmistadCreada) -> Self {
        Self {
            amistad_id: invitacion.amistad_id,
            nombre_usuario: invitacion.nombre_usuario,
            nombre_visible: invitacion.nombre_visible,
            fecha_alta: invitacion.fecha_alta,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct PeticionResponderInvitacionAmistad {
    pub aceptar: bool,
}

#[derive(Debug, Serialize)]
pub struct RespuestaAmistadRespondida {
    pub amistad_id: String,
    pub estado: &'static str,
    pub fecha_actualizacion: String,
}

impl From<InvitacionAmistadRespondida> for RespuestaAmistadRespondida {
    fn from(respuesta: InvitacionAmistadRespondida) -> Self {
        Self {
            amistad_id: respuesta.amistad_id,
            estado: estado_a_texto(respuesta.estado),
            fecha_actualizacion: respuesta.fecha_actualizacion,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RespuestaRelacionAmistad {
    pub amistad_id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub fecha_alta: String,
}

impl From<RelacionAmistad> for RespuestaRelacionAmistad {
    fn from(relacion: RelacionAmistad) -> Self {
        Self {
            amistad_id: relacion.id,
            nombre_usuario: relacion.nombre_usuario,
            nombre_visible: relacion.nombre_visible,
            fecha_alta: relacion.fecha_alta,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RespuestaListadoAmistades {
    pub amigos: Vec<RespuestaRelacionAmistad>,
    pub enviadas: Vec<RespuestaRelacionAmistad>,
    pub recibidas: Vec<RespuestaRelacionAmistad>,
}

impl From<ListadoAmistades> for RespuestaListadoAmistades {
    fn from(listado: ListadoAmistades) -> Self {
        Self {
            amigos: listado.amigos.into_iter().map(Into::into).collect(),
            enviadas: listado.enviadas.into_iter().map(Into::into).collect(),
            recibidas: listado.recibidas.into_iter().map(Into::into).collect(),
        }
    }
}

pub async fn buscar_usuario(
    State(estado): State<Arc<EstadoServidor>>,
    _autenticado: UsuarioAutenticado,
    Query(parametros): Query<ParametrosBuscarUsuario>,
) -> Result<Json<RespuestaUsuarioEncontrado>, ErrorHttp> {
    let Some(nombre_usuario) = parametros.usuario else {
        return Err(mapear_error_buscar_usuario(
            ErrorBuscarUsuario::NombreUsuarioVacio,
        ));
    };
    let resultado = BuscarUsuario::nuevo(estado.repositorio.as_ref())
        .ejecutar(&nombre_usuario)
        .await
        .map_err(mapear_error_buscar_usuario)?;
    Ok(Json(resultado.into()))
}

pub async fn invitar_amistad(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Json(peticion): Json<PeticionInvitarAmistad>,
) -> Result<(StatusCode, Json<RespuestaInvitacionAmistad>), ErrorHttp> {
    let resultado = InvitarAmistad::nuevo(
        estado.amistades.as_ref(),
        estado.repositorio.as_ref(),
        estado.generador_ids.as_ref(),
        estado.reloj.as_ref(),
    )
    .ejecutar(&autenticado.usuario_id, &peticion.nombre_usuario)
    .await
    .map_err(mapear_error_invitar_amistad)?;
    Ok((StatusCode::CREATED, Json(resultado.into())))
}

pub async fn listar_amistades(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
) -> Result<Json<RespuestaListadoAmistades>, ErrorHttp> {
    let resultado = ListarAmistades::nuevo(estado.amistades.as_ref(), estado.repositorio.as_ref())
        .ejecutar(&autenticado.usuario_id)
        .await
        .map_err(mapear_error_listar_amistades)?;
    Ok(Json(resultado.into()))
}

pub async fn responder_invitacion_amistad(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Path(id): Path<String>,
    Json(peticion): Json<PeticionResponderInvitacionAmistad>,
) -> Result<Json<RespuestaAmistadRespondida>, ErrorHttp> {
    let resultado =
        ResponderInvitacionAmistad::nuevo(estado.amistades.as_ref(), estado.reloj.as_ref())
            .ejecutar(
                &autenticado.usuario_id,
                &id,
                SolicitudResponderInvitacionAmistad {
                    aceptar: peticion.aceptar,
                },
            )
            .await
            .map_err(mapear_error_responder_amistad)?;
    Ok(Json(resultado.into()))
}

pub async fn eliminar_amistad(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorHttp> {
    EliminarAmistad::nuevo(estado.amistades.as_ref())
        .ejecutar(&autenticado.usuario_id, &id)
        .await
        .map_err(mapear_error_eliminar_amistad)?;
    Ok(StatusCode::NO_CONTENT)
}

fn mapear_error_buscar_usuario(error: ErrorBuscarUsuario) -> ErrorHttp {
    match error {
        ErrorBuscarUsuario::NombreUsuarioVacio => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "datos_invalidos",
            error.to_string(),
            Some("usuario"),
        ),
        ErrorBuscarUsuario::UsuarioNoEncontrado => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "usuario_no_encontrado",
            error.to_string(),
            Some("usuario"),
        ),
        ErrorBuscarUsuario::Repositorio(_) => ErrorHttp::interno(),
    }
}

fn mapear_error_invitar_amistad(error: ErrorInvitarAmistad) -> ErrorHttp {
    match error {
        ErrorInvitarAmistad::AutoInvitacion => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "auto_invitacion",
            error.to_string(),
            Some("nombre_usuario"),
        ),
        ErrorInvitarAmistad::UsuarioNoEncontrado => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "usuario_no_encontrado",
            error.to_string(),
            Some("nombre_usuario"),
        ),
        ErrorInvitarAmistad::InvitacionPendienteDuplicada => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "invitacion_pendiente_duplicada",
            error.to_string(),
            Some("nombre_usuario"),
        ),
        ErrorInvitarAmistad::YaSonAmigos => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "ya_son_amigos",
            error.to_string(),
            Some("nombre_usuario"),
        ),
        ErrorInvitarAmistad::RepositorioUsuarios(_)
        | ErrorInvitarAmistad::RepositorioAmistades(_) => ErrorHttp::interno(),
    }
}

fn mapear_error_responder_amistad(error: ErrorResponderInvitacionAmistad) -> ErrorHttp {
    match error {
        ErrorResponderInvitacionAmistad::InvitacionNoEncontrada => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "invitacion_no_encontrada",
            error.to_string(),
            None,
        ),
        ErrorResponderInvitacionAmistad::NoDestinatario => ErrorHttp::nuevo(
            StatusCode::FORBIDDEN,
            "accion_no_permitida",
            error.to_string(),
            None,
        ),
        ErrorResponderInvitacionAmistad::InvitacionYaRespondida => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "invitacion_ya_respondida",
            error.to_string(),
            None,
        ),
        ErrorResponderInvitacionAmistad::Repositorio(_) => ErrorHttp::interno(),
    }
}

fn mapear_error_listar_amistades(error: ErrorListarAmistades) -> ErrorHttp {
    match error {
        ErrorListarAmistades::RepositorioAmistades(_)
        | ErrorListarAmistades::RepositorioUsuarios(_) => ErrorHttp::interno(),
    }
}

fn mapear_error_eliminar_amistad(error: ErrorEliminarAmistad) -> ErrorHttp {
    match error {
        ErrorEliminarAmistad::AmistadNoEncontrada => ErrorHttp::nuevo(
            StatusCode::NOT_FOUND,
            "amistad_no_encontrada",
            error.to_string(),
            None,
        ),
        ErrorEliminarAmistad::Repositorio(_) => ErrorHttp::interno(),
    }
}

fn estado_a_texto(estado: EstadoAmistad) -> &'static str {
    match estado {
        EstadoAmistad::Pendiente => "pendiente",
        EstadoAmistad::Aceptada => "aceptada",
        EstadoAmistad::Rechazada => "rechazada",
        EstadoAmistad::Eliminada => "eliminada",
    }
}
