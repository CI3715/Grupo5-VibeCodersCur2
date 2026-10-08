use std::env;
use std::error::Error;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

// Se puede cambiar con la variable de entorno SERVER_URL que si http://192.168.1.10:8000
const URL_POR_DEFECTO: &str = "http://127.0.0.1:8000";
const TIEMPO_LIMITE: Duration = Duration::from_secs(5);

/// Cuerpo que devuelve GET /ping
#[derive(Debug, Serialize, Deserialize)]
pub struct RespuestaServidor {
    estado: String,
    mensaje: String,
    version: String,
    timestamp: String,
}

/// Lo que recibe la interfaz: la respuesta del servidor más la latencia medida.
/// Coincide con `PingResponse` de cliente/src/types/ping.ts.
#[derive(Debug, Serialize)]
pub struct PingResponse {
    #[serde(flatten)]
    respuesta: RespuestaServidor,
    latencia_ms: u64,
}

#[tauri::command]
pub async fn ping_servidor() -> Result<PingResponse, String> {
    let url_base = env::var("SERVER_URL").unwrap_or_else(|_| URL_POR_DEFECTO.to_string());
    hacer_ping(&url_base).await
}

async fn hacer_ping(url_base: &str) -> Result<PingResponse, String> {
    let url = format!("{}/ping", url_base.trim_end_matches('/'));

    let cliente = reqwest::Client::builder()
        .timeout(TIEMPO_LIMITE)
        .build()
        .map_err(|e| format!("No se pudo crear el cliente HTTP: {e}"))?;

    let inicio = Instant::now();

    let respuesta = cliente
        .get(&url)
        .send()
        .await
        .map_err(|e| describir_error(&url, &e))?;

    let estado_http = respuesta.status();
    if !estado_http.is_success() {
        return Err(format!(
            "El servidor respondió con estado {estado_http} ({url})"
        ));
    }

    let cuerpo = respuesta
        .bytes()
        .await
        .map_err(|e| describir_error(&url, &e))?;

    // La latencia cubre el viaje completo: envío de la petición y recepción del cuerpo.
    let latencia_ms = inicio.elapsed().as_millis() as u64;

    let respuesta: RespuestaServidor = serde_json::from_slice(&cuerpo)
        .map_err(|e| format!("Respuesta inválida del servidor ({url}): {e}"))?;

    Ok(PingResponse {
        respuesta,
        latencia_ms,
    })
}

fn describir_error(url: &str, error: &reqwest::Error) -> String {
    if error.is_timeout() {
        return format!(
            "El servidor no respondió en {} s ({url})",
            TIEMPO_LIMITE.as_secs()
        );
    }

    // El mensaje de reqwest es genérico; la causa útil (p. ej. "Connection refused")
    // está al final de la cadena de errores.
    let mut causa: &dyn Error = error;
    while let Some(siguiente) = causa.source() {
        causa = siguiente;
    }

    if error.is_connect() {
        format!("No se pudo establecer comunicación con el servidor ({url}): {causa}")
    } else {
        format!("Error al consultar el servidor ({url}): {causa}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    // Servidor HTTP mínimo que atiende una sola petición con la respuesta indicada.
    fn servidor_falso(estado: &str, cuerpo: &str) -> String {
        let respuesta = format!(
            "HTTP/1.1 {estado}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
            cuerpo.len()
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let direccion = listener.local_addr().unwrap();

        thread::spawn(move || {
            let (mut conexion, _) = listener.accept().unwrap();
            let mut peticion = [0; 1024];
            let _ = conexion.read(&mut peticion);
            conexion.write_all(respuesta.as_bytes()).unwrap();
        });

        format!("http://{direccion}")
    }

    #[test]
    fn devuelve_la_respuesta_con_latencia() {
        let url = servidor_falso(
            "200 OK",
            r#"{"estado":"ok","mensaje":"Servidor Cuentas Claras activo","version":"0.1.0","timestamp":"2026-10-07T12:00:00Z"}"#,
        );

        let resultado = tauri::async_runtime::block_on(hacer_ping(&url)).unwrap();
        let json = serde_json::to_value(&resultado).unwrap();

        assert_eq!(json["estado"], "ok");
        assert_eq!(json["mensaje"], "Servidor Cuentas Claras activo");
        assert_eq!(json["version"], "0.1.0");
        assert_eq!(json["timestamp"], "2026-10-07T12:00:00Z");
        assert!(json["latencia_ms"].is_u64());
    }

    #[test]
    fn falla_si_el_servidor_no_esta_levantado() {
        // Se reserva un puerto libre y se cierra para que nadie escuche en él.
        let direccion = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();

        let error =
            tauri::async_runtime::block_on(hacer_ping(&format!("http://{direccion}"))).unwrap_err();

        assert!(
            error.starts_with("No se pudo establecer comunicación con el servidor"),
            "{error}"
        );
    }

    #[test]
    fn falla_si_el_servidor_responde_con_error() {
        let url = servidor_falso("500 Internal Server Error", "");

        let error = tauri::async_runtime::block_on(hacer_ping(&url)).unwrap_err();

        assert!(error.contains("500"), "{error}");
    }

    #[test]
    fn falla_si_la_respuesta_no_es_json_valido() {
        let url = servidor_falso("200 OK", "no es json");

        let error = tauri::async_runtime::block_on(hacer_ping(&url)).unwrap_err();

        assert!(
            error.starts_with("Respuesta inválida del servidor"),
            "{error}"
        );
    }
}
