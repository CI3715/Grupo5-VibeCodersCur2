use axum::{
    routing::get,
    Router,
};

mod ping;

use ping::ping;

async fn inicio() -> &'static str {
    "API de Cuentas Claras"
}

pub fn crear_router() -> Router {
    Router::new()
        .route("/", get(inicio))
        .route("/ping", get(ping))
}