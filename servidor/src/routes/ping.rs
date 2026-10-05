use axum::{Json};
use chrono::{SecondsFormat, Utc};
use serde::Serialize;

#[derive(Serialize)]
pub struct PingResponse {
    estado: &'static str,
    mensaje: &'static str,
    version: &'static str,
    timestamp: String,
}

pub async fn ping() -> Json<PingResponse> {
    let response = PingResponse {
        estado: "ok",
        mensaje: "Servidor Cuentas Claras activo",
        version: "0.1.0",
        timestamp: Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
    };

    Json(response)
}