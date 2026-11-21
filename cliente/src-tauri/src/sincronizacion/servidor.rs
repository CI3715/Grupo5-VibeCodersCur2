//! Las dos llamadas al servidor que necesita la sincronización:
//! `GET /cambios` y `POST /grupos/{id}/gastos` con `Idempotency-Key`.
//!
//! Van en un adaptador propio y no en `ClienteSocial` porque ese puerto no
//! deja enviar encabezados extra, y el servidor exige `Idempotency-Key` al
//! registrar un gasto. Así no hace falta cambiar el puerto compartido.
//!
//! Lo único que viaja es el token y los datos del gasto de grupo (concepto,
//! monto, fecha, pagador y regla). Nunca cuentas, movimientos, saldos ni
//! tasas (INV-16).

use std::env;
use std::future::Future;
use std::time::Duration;

use aplicacion::puertos::ErrorClienteSocial;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use serde::Deserialize;

use super::contrato::{LoteRemoto, leer_lote, ruta_cambios};

const URL_POR_DEFECTO: &str = "http://127.0.0.1:8000";
const TIEMPO_LIMITE: Duration = Duration::from_secs(10);
const TIEMPO_CONEXION: Duration = Duration::from_secs(3);

/// Nombre del encabezado, tal como lo lee el servidor.
pub const ENCABEZADO_IDEMPOTENCIA: &str = "Idempotency-Key";

/// Ruta para registrar un gasto en un grupo. El id se codifica para que nunca
/// pueda cambiar la ruta.
pub fn ruta_gastos_grupo(grupo_id: &str) -> String {
    let codificado: String = grupo_id
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            otro => format!("%{otro:02X}"),
        })
        .collect();
    format!("/grupos/{codificado}/gastos")
}

/// Lo que la sincronización le pide al servidor. Los futuros son `Send` para
/// poder esperarlos desde los comandos asíncronos de Tauri.
pub trait ServidorSincronizacion {
    /// `GET /cambios?desde=<desde>`.
    fn leer_cambios(
        &self,
        token: &str,
        desde: i64,
    ) -> impl Future<Output = Result<LoteRemoto, ErrorClienteSocial>> + Send;

    /// `POST /grupos/{grupo_id}/gastos` con `Idempotency-Key: <clave>`.
    /// 201 y 200 (clave ya procesada) son éxito; 409 llega como `Rechazada`.
    fn enviar_gasto(
        &self,
        token: &str,
        grupo_id: &str,
        cuerpo: &str,
        clave: &str,
    ) -> impl Future<Output = Result<String, ErrorClienteSocial>> + Send;
}

/// Formato único de error del servidor: `{ codigo, mensaje, campo? }`.
#[derive(Deserialize)]
struct CuerpoError {
    codigo: String,
    mensaje: String,
    campo: Option<String>,
}

pub struct ServidorSincronizacionHttp {
    url_base: String,
    http: reqwest::Client,
}

impl ServidorSincronizacionHttp {
    /// La misma variable `SERVER_URL` que usan el resto de los adaptadores.
    pub fn desde_entorno() -> Self {
        Self::nuevo(&env::var("SERVER_URL").unwrap_or_else(|_| URL_POR_DEFECTO.to_string()))
    }

    pub fn nuevo(url_base: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(TIEMPO_LIMITE)
            .connect_timeout(TIEMPO_CONEXION)
            .build()
            .unwrap_or_default();
        Self {
            url_base: url_base.trim_end_matches('/').to_string(),
            http,
        }
    }

    fn url(&self, ruta: &str) -> String {
        format!("{}{ruta}", self.url_base)
    }

    async fn enviar(
        &self,
        peticion: reqwest::RequestBuilder,
    ) -> Result<String, ErrorClienteSocial> {
        let respuesta = peticion.send().await.map_err(error_de_red)?;
        let estado = respuesta.status();
        let cuerpo = respuesta.bytes().await.map_err(error_de_red)?;

        if estado.is_success() {
            return String::from_utf8(cuerpo.to_vec()).map_err(|_| {
                ErrorClienteSocial::Inesperada(format!("respuesta {estado} que no es texto"))
            });
        }

        match serde_json::from_slice::<CuerpoError>(&cuerpo) {
            Ok(error) if estado.is_client_error() => Err(ErrorClienteSocial::Rechazada {
                estado: estado.as_u16(),
                codigo: error.codigo,
                mensaje: error.mensaje,
                campo: error.campo,
            }),
            // Un 401 sin el formato único (por ejemplo, de un proxy) sigue
            // siendo un token rechazado.
            _ if estado.as_u16() == 401 => Err(ErrorClienteSocial::Rechazada {
                estado: 401,
                codigo: "no_autorizado".to_string(),
                mensaje: "Tu sesión venció.".to_string(),
                campo: None,
            }),
            _ => Err(ErrorClienteSocial::Inesperada(format!(
                "el servidor respondió {estado}"
            ))),
        }
    }
}

/// Sin respuesta (apagado, sin red, tiempo agotado) es "sin conexión". Solo
/// una URL mal formada es un error inesperado.
fn error_de_red(error: reqwest::Error) -> ErrorClienteSocial {
    if error.is_builder() {
        ErrorClienteSocial::Inesperada(format!("petición mal formada: {error}"))
    } else {
        ErrorClienteSocial::SinConexion
    }
}

impl ServidorSincronizacion for ServidorSincronizacionHttp {
    async fn leer_cambios(
        &self,
        token: &str,
        desde: i64,
    ) -> Result<LoteRemoto, ErrorClienteSocial> {
        let peticion = self
            .http
            .get(self.url(&ruta_cambios(desde)))
            .header(AUTHORIZATION, format!("Bearer {token}"));
        let cuerpo = self.enviar(peticion).await?;
        leer_lote(&cuerpo).map_err(|e| {
            ErrorClienteSocial::Inesperada(format!("GET /cambios con un cuerpo inválido: {e}"))
        })
    }

    async fn enviar_gasto(
        &self,
        token: &str,
        grupo_id: &str,
        cuerpo: &str,
        clave: &str,
    ) -> Result<String, ErrorClienteSocial> {
        let peticion = self
            .http
            .post(self.url(&ruta_gastos_grupo(grupo_id)))
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header(ENCABEZADO_IDEMPOTENCIA, clave)
            .header(CONTENT_TYPE, "application/json")
            .body(cuerpo.to_string());
        self.enviar(peticion).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    /// Servidor HTTP mínimo: atiende una petición, responde lo indicado y
    /// devuelve la petición recibida (encabezados y cuerpo) para revisarla.
    fn servidor_falso(estado: &str, cuerpo: &str) -> (String, mpsc::Receiver<String>) {
        let respuesta = format!(
            "HTTP/1.1 {estado}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
            cuerpo.len()
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let direccion = listener.local_addr().unwrap();
        let (enviar, recibir) = mpsc::channel();

        thread::spawn(move || {
            let (mut conexion, _) = listener.accept().unwrap();
            let mut datos = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let leidos = conexion.read(&mut buffer).unwrap_or(0);
                if leidos == 0 {
                    break;
                }
                datos.extend_from_slice(&buffer[..leidos]);
                let texto = String::from_utf8_lossy(&datos).to_string();
                if let Some(fin) = texto.find("\r\n\r\n") {
                    let largo = texto[..fin]
                        .lines()
                        .find_map(|l| {
                            l.to_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if datos.len() >= fin + 4 + largo {
                        break;
                    }
                }
            }
            let _ = enviar.send(String::from_utf8_lossy(&datos).to_string());
            conexion.write_all(respuesta.as_bytes()).unwrap();
        });

        (format!("http://{direccion}"), recibir)
    }

    fn esperar<F: Future>(futuro: F) -> F::Output {
        tauri::async_runtime::block_on(futuro)
    }

    #[test]
    fn el_gasto_viaja_con_token_y_clave_de_idempotencia() {
        let (url, recibida) = servidor_falso("201 Created", r#"{"id":"e-1"}"#);
        let servidor = ServidorSincronizacionHttp::nuevo(&url);

        let respuesta = esperar(servidor.enviar_gasto(
            "token-ana",
            "g-1",
            r#"{"concepto":"Cena"}"#,
            "clave-123",
        ))
        .unwrap();

        assert_eq!(respuesta, r#"{"id":"e-1"}"#);
        let peticion = recibida.recv().unwrap();
        assert!(
            peticion.starts_with("POST /grupos/g-1/gastos "),
            "{peticion}"
        );
        let minusculas = peticion.to_lowercase();
        assert!(minusculas.contains("authorization: bearer token-ana"));
        assert!(minusculas.contains("idempotency-key: clave-123"));
        assert!(peticion.ends_with(r#"{"concepto":"Cena"}"#));
    }

    #[test]
    fn la_clave_ya_procesada_200_tambien_es_exito() {
        let (url, _) = servidor_falso("200 OK", r#"{"id":"e-1"}"#);
        let servidor = ServidorSincronizacionHttp::nuevo(&url);

        assert!(esperar(servidor.enviar_gasto("t", "g-1", "{}", "clave-123")).is_ok());
    }

    #[test]
    fn el_409_llega_como_rechazo_con_su_mensaje() {
        let (url, _) = servidor_falso(
            "409 Conflict",
            r#"{"codigo":"clave_con_datos_distintos","mensaje":"La clave ya se usó con otros datos."}"#,
        );
        let servidor = ServidorSincronizacionHttp::nuevo(&url);

        let error = esperar(servidor.enviar_gasto("t", "g-1", "{}", "clave-123")).unwrap_err();

        assert_eq!(
            error,
            ErrorClienteSocial::Rechazada {
                estado: 409,
                codigo: "clave_con_datos_distintos".to_string(),
                mensaje: "La clave ya se usó con otros datos.".to_string(),
                campo: None,
            }
        );
    }

    #[test]
    fn pide_los_cambios_desde_el_cursor() {
        let (url, recibida) =
            servidor_falso("200 OK", r#"{"eventos":[],"cursor":12,"hay_mas":false}"#);
        let servidor = ServidorSincronizacionHttp::nuevo(&url);

        let lote = esperar(servidor.leer_cambios("token-ana", 12)).unwrap();

        assert_eq!(lote.cursor, 12);
        let peticion = recibida.recv().unwrap();
        assert!(peticion.starts_with("GET /cambios?desde=12 "), "{peticion}");
        // GET /cambios no lleva cuerpo: la app no le cuenta nada al servidor.
        assert!(peticion.ends_with("\r\n\r\n"), "{peticion}");
    }

    #[test]
    fn un_401_sin_formato_sigue_siendo_no_autorizado() {
        let (url, _) = servidor_falso("401 Unauthorized", "");
        let servidor = ServidorSincronizacionHttp::nuevo(&url);

        let error = esperar(servidor.leer_cambios("vencido", 0)).unwrap_err();

        assert!(error.es_no_autorizado());
    }

    #[test]
    fn sin_servidor_es_sin_conexion() {
        // Puerto que nadie escucha.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let servidor = ServidorSincronizacionHttp::nuevo(&url);

        let error = esperar(servidor.leer_cambios("t", 0)).unwrap_err();

        assert_eq!(error, ErrorClienteSocial::SinConexion);
    }

    #[test]
    fn el_id_del_grupo_no_puede_cambiar_la_ruta() {
        assert_eq!(ruta_gastos_grupo("g-1"), "/grupos/g-1/gastos");
        assert_eq!(
            ruta_gastos_grupo("../usuarios"),
            "/grupos/..%2Fusuarios/gastos"
        );
    }
}
