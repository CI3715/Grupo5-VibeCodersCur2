use axum::{
    routing::get,
    Router,
};

mod ping;

use ping::ping;

// Handler para la ruta raíz del servidor.
// Devuelve un mensaje simple que identifica la API.
async fn inicio() -> &'static str {
    "API de Cuentas Claras"
}

// Construye y devuelve el router principal del servidor.
pub fn crear_router() -> Router {
    Router::new()
        .route("/", get(inicio))
        .route("/ping", get(ping))
}