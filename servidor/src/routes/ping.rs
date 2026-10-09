use axum::{Json};
use chrono::{SecondsFormat, Utc};
use serde::Serialize;

// Estructura de la respuesta enviada por el endpoint GET /ping.
#[derive(Serialize)]
pub struct PingResponse {
    estado: &'static str,
    mensaje: &'static str,
    version: &'static str,
    timestamp: String,
}

// Handler del endpoint GET /ping.
// Devuelve información básica para confirmar que el servidor está activo.
pub async fn ping() -> Json<PingResponse> {
    let response = PingResponse {
        estado: "ok",
        mensaje: "Servidor Cuentas Claras activo",
        version: "0.1.0",
        // Genera la fecha y hora actual en UTC con formato RFC 3339.
        timestamp: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
    };

    Json(response)
}