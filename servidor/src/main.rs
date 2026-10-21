mod routes;

use std::env;
use std::path::PathBuf;
use infraestructura::identificador_dispositivo::IdentificadorDispositivoArchivo;

#[tokio::main]
async fn main() {
    // Inicializar el identificador de dispositivo (se genera una vez y persiste en disco)
    let ruta_archivo = PathBuf::from("device_id.txt");
    let _dispositivo_adapter = IdentificadorDispositivoArchivo::new(ruta_archivo)
        .expect("No se pudo inicializar el identificador de dispositivo");
        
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