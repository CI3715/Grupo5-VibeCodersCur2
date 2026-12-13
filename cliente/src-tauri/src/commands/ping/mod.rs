//! Comando Tauri `ping_servidor`.
//!
//! La petición HTTP y el manejo de errores viven en `logica`, para poder
//! probarlos sin el runtime de Tauri.

mod logica;

pub use logica::PingResponse;

use crate::servidor_url::url_servidor;

#[tauri::command]
pub async fn ping_servidor() -> Result<PingResponse, String> {
    logica::hacer_ping(&url_servidor()).await
}
