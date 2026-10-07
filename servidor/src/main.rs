mod routes;

use std::env;

#[tokio::main]
async fn main() {
    let app = routes::crear_router();

    let direction = env::var("SERVER_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8000".to_string());

    let listener = tokio::net::TcpListener::bind(&direction)
        .await
        .unwrap();

    println!("Servidor ejecutándose en http://{}", direction);

    axum::serve(listener, app)
        .await
        .unwrap();
}