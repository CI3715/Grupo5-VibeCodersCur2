use std::sync::Arc;

use axum::{Json, extract::State, http::StatusCode};

use serde::{Deserialize, Serialize};

use crate::aplicacion::casos_uso::{
    ErrorObtenerPerfil, ErrorRegistrarUsuario, ObtenerPerfil, RegistrarUsuario,
    SolicitudRegistrarUsuario, UsuarioRegistrado,
};

use super::{EstadoServidor, autenticacion::UsuarioAutenticado, error::ErrorHttp};

/// Cuerpo JSON recibido por POST /usuarios.
///
/// IMPORTANTE:
/// intencionalmente NO derivamos Debug.
/// De esa forma una impresión accidental de la petición
/// no expone la contraseña.
#[derive(Deserialize)]
pub struct PeticionRegistrarUsuario {
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub contrasena: String,
}

/// Respuesta pública de un registro exitoso.
///
/// Nunca contiene contraseña ni hash.
#[derive(Debug, Serialize)]
pub struct RespuestaUsuario {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

impl From<UsuarioRegistrado> for RespuestaUsuario {
    fn from(usuario: UsuarioRegistrado) -> Self {
        Self {
            id: usuario.id,
            nombre_usuario: usuario.nombre_usuario,
            nombre_visible: usuario.nombre_visible,
            correo: usuario.correo,
            fecha_alta: usuario.fecha_alta,
        }
    }
}

/// Respuesta pública de GET /usuarios/yo.
///
/// No incluye hash ni contraseña.
#[derive(Debug, Serialize)]
pub struct RespuestaPerfil {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

/// POST /usuarios
///
/// Registra un usuario nuevo y devuelve HTTP 201.
pub async fn registrar_usuario(
    State(estado): State<Arc<EstadoServidor>>,

    Json(peticion): Json<PeticionRegistrarUsuario>,
) -> Result<(StatusCode, Json<RespuestaUsuario>), ErrorHttp> {
    let caso = RegistrarUsuario::nuevo(
        estado.repositorio.as_ref(),
        estado.hasher.as_ref(),
        estado.reloj.as_ref(),
        estado.generador_ids.as_ref(),
    );

    let resultado = caso
        .ejecutar(SolicitudRegistrarUsuario {
            nombre_usuario: peticion.nombre_usuario,

            nombre_visible: peticion.nombre_visible,

            correo: peticion.correo,

            contrasena: peticion.contrasena,
        })
        .await
        .map_err(mapear_error_registro)?;

    Ok((StatusCode::CREATED, Json(RespuestaUsuario::from(resultado))))
}

/// GET /usuarios/yo
///
/// Solo se ejecuta cuando UsuarioAutenticado
/// ya verificó correctamente el token Bearer.
pub async fn obtener_perfil(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
) -> Result<Json<RespuestaPerfil>, ErrorHttp> {
    let caso = ObtenerPerfil::nuevo(estado.repositorio.as_ref());

    let perfil = caso
        .ejecutar(&autenticado.usuario_id)
        .await
        .map_err(mapear_error_perfil)?;

    Ok(Json(RespuestaPerfil {
        id: perfil.id,

        nombre_usuario: perfil.nombre_usuario,

        nombre_visible: perfil.nombre_visible,

        correo: perfil.correo,

        fecha_alta: perfil.fecha_alta,
    }))
}

/// Traduce los errores del caso de uso
/// a los códigos HTTP acordados.
fn mapear_error_registro(error: ErrorRegistrarUsuario) -> ErrorHttp {
    match error {
        ErrorRegistrarUsuario::DatosInvalidos(error) => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "datos_invalidos",
            error.to_string(),
            Some(error.campo()),
        ),

        ErrorRegistrarUsuario::NombreUsuarioDuplicado => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "nombre_usuario_duplicado",
            error.to_string(),
            Some("nombre_usuario"),
        ),

        ErrorRegistrarUsuario::CorreoDuplicado => ErrorHttp::nuevo(
            StatusCode::CONFLICT,
            "correo_duplicado",
            error.to_string(),
            Some("correo"),
        ),

        ErrorRegistrarUsuario::Hasher(_) | ErrorRegistrarUsuario::Repositorio(_) => {
            // No enviamos detalles internos de
            // hashing o base de datos al cliente.
            ErrorHttp::interno()
        }
    }
}

/// Traduce los errores de ObtenerPerfil
/// al contrato HTTP.
fn mapear_error_perfil(error: ErrorObtenerPerfil) -> ErrorHttp {
    match error {
        // Si un token válido apunta a un usuario
        // inexistente, lo tratamos como una
        // autenticación no válida.
        ErrorObtenerPerfil::UsuarioNoEncontrado => ErrorHttp::nuevo(
            StatusCode::UNAUTHORIZED,
            "token_invalido",
            "El token de acceso no es válido.",
            None,
        ),

        ErrorObtenerPerfil::Repositorio(_) => ErrorHttp::interno(),
    }
}
