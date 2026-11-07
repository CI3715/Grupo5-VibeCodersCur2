use std::sync::Arc;

use axum::{Json, extract::State};

use serde::{Deserialize, Serialize};

use crate::aplicacion::casos_uso::{ErrorIniciarSesion, IniciarSesion, SolicitudIniciarSesion};

use super::{EstadoServidor, error::ErrorHttp};

/// Datos recibidos por POST /sesiones.
///
/// No derivamos Debug para evitar que una impresión
/// accidental exponga la contraseña en los logs.
#[derive(Deserialize)]
pub struct PeticionIniciarSesion {
    pub correo: String,
    pub contrasena: String,
}

/// Respuesta de un inicio de sesión exitoso.
///
/// El token es temporal y su fecha de vencimiento
/// se informa explícitamente al cliente.
#[derive(Debug, Serialize)]
pub struct RespuestaSesion {
    pub token: String,
    pub vence_en: String,
}

/// POST /sesiones
///
/// Verifica las credenciales y, si son válidas,
/// devuelve una clave de acceso temporal.
pub async fn iniciar_sesion(
    State(estado): State<Arc<EstadoServidor>>,
    Json(peticion): Json<PeticionIniciarSesion>,
) -> Result<Json<RespuestaSesion>, ErrorHttp> {
    let caso = IniciarSesion::nuevo(
        estado.repositorio.as_ref(),
        estado.hasher.as_ref(),
        estado.tokens.as_ref(),
        estado.reloj.as_ref(),
    );

    let resultado = caso
        .ejecutar(SolicitudIniciarSesion {
            correo: peticion.correo,
            contrasena: peticion.contrasena,
        })
        .await
        .map_err(mapear_error_inicio_sesion)?;

    Ok(Json(RespuestaSesion {
        token: resultado.token,
        vence_en: resultado.vence_en,
    }))
}

/// Traduce los errores del caso de uso
/// al contrato HTTP de la API.
fn mapear_error_inicio_sesion(error: ErrorIniciarSesion) -> ErrorHttp {
    match error {
        // El mismo 401 y el mismo mensaje se utilizan
        // exista o no el usuario.
        ErrorIniciarSesion::CredencialesIncorrectas => ErrorHttp::nuevo(
            axum::http::StatusCode::UNAUTHORIZED,
            "credenciales_invalidas",
            "Correo o contraseña incorrectos.",
            None,
        ),

        ErrorIniciarSesion::Repositorio(_)
        | ErrorIniciarSesion::Hasher(_)
        | ErrorIniciarSesion::Token(_) => {
            // Nunca exponemos detalles de Postgres,
            // hashing o JWT al cliente.
            ErrorHttp::interno()
        }
    }
}
