use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

use serde::Serialize;

/// Formato único de errores de la API.
///
/// Todas las rutas de autenticación devolverán:
///
/// {
///     "codigo": "...",
///     "mensaje": "...",
///     "campo": "..." // opcional
/// }
#[derive(Debug, Clone, Serialize)]
pub struct CuerpoError {
    pub codigo: String,
    pub mensaje: String,

    /// No incluimos el campo en el JSON cuando
    /// el error no pertenece a un input concreto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campo: Option<String>,
}

/// Error HTTP interno utilizado por los handlers.
#[derive(Debug)]
pub struct ErrorHttp {
    estado: StatusCode,
    cuerpo: CuerpoError,
}

impl ErrorHttp {
    /// Construye un error HTTP con el formato común.
    pub fn nuevo(
        estado: StatusCode,
        codigo: impl Into<String>,
        mensaje: impl Into<String>,
        campo: Option<&str>,
    ) -> Self {
        Self {
            estado,

            cuerpo: CuerpoError {
                codigo: codigo.into(),
                mensaje: mensaje.into(),
                campo: campo.map(str::to_string),
            },
        }
    }

    /// Respuesta utilizada para fallos internos que no
    /// deben exponer detalles técnicos al cliente.
    pub fn interno() -> Self {
        Self::nuevo(
            StatusCode::INTERNAL_SERVER_ERROR,
            "error_interno",
            "Ocurrió un error interno en el servidor.",
            None,
        )
    }
}

impl IntoResponse for ErrorHttp {
    fn into_response(self) -> Response {
        (self.estado, Json(self.cuerpo)).into_response()
    }
}
