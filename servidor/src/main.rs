mod routes;

use std::env;

#[tokio::main]
async fn main() {
    // Crea el router principal con las rutas definidas en el módulo routes.
    let app = routes::crear_router();

    // Obtiene la dirección del servidor desde la variable de entorno SERVER_ADDR.
    // Si no existe, utiliza 127.0.0.1:8000 como valor por defecto.
    let direction = env::var("SERVER_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8000".to_string());

    // Abre un listener TCP en la dirección configurada.
    let listener = tokio::net::TcpListener::bind(&direction)
        .await
        .unwrap();

    println!("Servidor ejecutándose en http://{}", direction);

    // Inicia el servidor Axum utilizando el listener y el router configurado.
    axum::serve(listener, app)
        .await
        .unwrap();
}