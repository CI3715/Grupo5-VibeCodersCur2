//! Implementación real de `ClienteSocial`: habla con el servidor por HTTP.
//!
//! Es la única puerta de la app hacia el servidor. Solo envía datos del
//! usuario y de lo compartido (amistades, grupos y gastos de grupo), nunca
//! cuentas, movimientos, saldos ni tasas personales (INV-16).

use std::env;
use std::time::Duration;

use aplicacion::puertos::{
    ClienteSocial, ErrorClienteSocial, MetodoHttp, PeticionSocial, SesionEmitida,
    SolicitudRegistroUsuario, UsuarioSocial,
};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE};
use serde::Deserialize;
use serde::de::DeserializeOwned;

// La misma variable que usa `ping_servidor`.
const URL_POR_DEFECTO: &str = "http://127.0.0.1:8000";
const TIEMPO_LIMITE: Duration = Duration::from_secs(5);
const TIEMPO_CONEXION: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
struct UsuarioRespuesta {
    id: String,
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    fecha_alta: String,
}

impl From<UsuarioRespuesta> for UsuarioSocial {
    fn from(u: UsuarioRespuesta) -> Self {
        Self {
            id: u.id,
            nombre_usuario: u.nombre_usuario,
            nombre_visible: u.nombre_visible,
            correo: u.correo,
            fecha_alta: u.fecha_alta,
        }
    }
}

#[derive(Deserialize)]
struct SesionRespuesta {
    token: String,
    vence_en: String,
}

/// Formato único de error del servidor: `{ codigo, mensaje, campo? }`.
#[derive(Deserialize)]
struct CuerpoError {
    codigo: String,
    mensaje: String,
    campo: Option<String>,
}

pub struct ClienteSocialHttp {
    url_base: String,
    http: reqwest::Client,
}

impl ClienteSocialHttp {
    /// Usa `SERVER_URL` o, si no está, `http://127.0.0.1:8000`.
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

    fn post_json(&self, ruta: &str, cuerpo: &serde_json::Value) -> reqwest::RequestBuilder {
        self.http
            .post(self.url(ruta))
            .header(CONTENT_TYPE, "application/json")
            .body(cuerpo.to_string())
    }

    /// Envía la petición y convierte la respuesta: 2xx al tipo esperado, 4xx
    /// con el formato único a `Rechazada`, y lo demás a `Inesperada`.
    async fn enviar<T: DeserializeOwned>(
        &self,
        peticion: reqwest::RequestBuilder,
    ) -> Result<T, ErrorClienteSocial> {
        let (estado, cuerpo) = self.enviar_crudo(peticion).await?;
        serde_json::from_slice(&cuerpo).map_err(|_| {
            ErrorClienteSocial::Inesperada(format!("respuesta {estado} con un cuerpo inválido"))
        })
    }

    /// Envía la petición: una respuesta 2xx devuelve su cuerpo; una 4xx con el
    /// formato único es `Rechazada`, y lo demás es `Inesperada`.
    async fn enviar_crudo(
        &self,
        peticion: reqwest::RequestBuilder,
    ) -> Result<(reqwest::StatusCode, Vec<u8>), ErrorClienteSocial> {
        let respuesta = peticion.send().await.map_err(error_de_red)?;
        let estado = respuesta.status();
        let cuerpo = respuesta.bytes().await.map_err(error_de_red)?;

        if estado.is_success() {
            return Ok((estado, cuerpo.to_vec()));
        }

        match serde_json::from_slice::<CuerpoError>(&cuerpo) {
            Ok(error) if estado.is_client_error() => Err(ErrorClienteSocial::Rechazada {
                estado: estado.as_u16(),
                codigo: error.codigo,
                mensaje: error.mensaje,
                campo: error.campo,
            }),
            _ => Err(ErrorClienteSocial::Inesperada(format!(
                "el servidor respondió {estado}"
            ))),
        }
    }
}

/// Sin respuesta del servidor (apagado, sin red, tiempo agotado) es "sin
/// conexión". Solo una URL mal escrita es un error inesperado.
fn error_de_red(error: reqwest::Error) -> ErrorClienteSocial {
    if error.is_builder() {
        ErrorClienteSocial::Inesperada(format!("petición mal formada: {error}"))
    } else {
        ErrorClienteSocial::SinConexion
    }
}

impl ClienteSocial for ClienteSocialHttp {
    async fn registrar_usuario(
        &self,
        solicitud: &SolicitudRegistroUsuario,
    ) -> Result<UsuarioSocial, ErrorClienteSocial> {
        let cuerpo = serde_json::json!({
            "nombre_usuario": solicitud.nombre_usuario,
            "nombre_visible": solicitud.nombre_visible,
            "correo": solicitud.correo,
            "contrasena": solicitud.contrasena,
        });
        self.enviar::<UsuarioRespuesta>(self.post_json("/usuarios", &cuerpo))
            .await
            .map(UsuarioSocial::from)
    }

    async fn iniciar_sesion(
        &self,
        correo: &str,
        contrasena: &str,
    ) -> Result<SesionEmitida, ErrorClienteSocial> {
        let cuerpo = serde_json::json!({ "correo": correo, "contrasena": contrasena });
        let sesion: SesionRespuesta = self.enviar(self.post_json("/sesiones", &cuerpo)).await?;
        Ok(SesionEmitida {
            token: sesion.token,
            vence_en: sesion.vence_en,
        })
    }

    async fn obtener_perfil(&self, token: &str) -> Result<UsuarioSocial, ErrorClienteSocial> {
        let peticion = self
            .http
            .get(self.url("/usuarios/yo"))
            .header(AUTHORIZATION, format!("Bearer {token}"));
        self.enviar::<UsuarioRespuesta>(peticion)
            .await
            .map(UsuarioSocial::from)
    }

    async fn llamar_autenticado(
        &self,
        token: &str,
        peticion: &PeticionSocial,
    ) -> Result<String, ErrorClienteSocial> {
        let url = self.url(&peticion.ruta);
        let mut solicitud = match peticion.metodo {
            MetodoHttp::Get => self.http.get(url),
            MetodoHttp::Post => self.http.post(url),
            MetodoHttp::Delete => self.http.delete(url),
        }
        .header(AUTHORIZATION, format!("Bearer {token}"));
        if let Some(cuerpo) = &peticion.cuerpo {
            solicitud = solicitud
                .header(CONTENT_TYPE, "application/json")
                .body(cuerpo.clone());
        }

        let (estado, cuerpo) = self.enviar_crudo(solicitud).await?;
        if cuerpo.iter().all(u8::is_ascii_whitespace) {
            return Ok("null".to_string());
        }
        let texto = String::from_utf8(cuerpo).map_err(|_| {
            ErrorClienteSocial::Inesperada(format!("respuesta {estado} que no es texto"))
        })?;
        // Solo se acepta JSON: así la interfaz nunca recibe HTML de error ni basura.
        serde_json::from_str::<serde_json::Value>(&texto).map_err(|_| {
            ErrorClienteSocial::Inesperada(format!("respuesta {estado} con un cuerpo inválido"))
        })?;
        Ok(texto)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    /// Servidor HTTP mínimo que atiende una petición, responde lo indicado y
    /// devuelve la petición recibida para revisarla.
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
            let _ = enviar.send(leer_peticion(&mut conexion));
            conexion.write_all(respuesta.as_bytes()).unwrap();
        });

        (format!("http://{direccion}"), recibir)
    }

    /// Lee hasta tener los encabezados y el cuerpo completos (según
    /// Content-Length): pueden llegar en varios paquetes TCP.
    fn leer_peticion(conexion: &mut std::net::TcpStream) -> String {
        const FIN_ENCABEZADOS: &str = "\r\n\r\n";
        let mut datos = Vec::new();
        let mut buffer = [0; 4096];
        loop {
            let leidos = conexion.read(&mut buffer).unwrap_or(0);
            if leidos == 0 {
                break;
            }
            datos.extend_from_slice(&buffer[..leidos]);
            let texto = String::from_utf8_lossy(&datos);
            if let Some(fin) = texto.find(FIN_ENCABEZADOS) {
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
        String::from_utf8_lossy(&datos).to_string()
    }

    fn esperar<F: std::future::Future>(futuro: F) -> F::Output {
        tauri::async_runtime::block_on(futuro)
    }

    const USUARIO: &str = r#"{"id":"u-1","nombre_usuario":"angel","nombre_visible":"Angel","correo":"angel@ejemplo.com","fecha_alta":"2026-11-08T12:00:00Z"}"#;

    fn solicitud() -> SolicitudRegistroUsuario {
        SolicitudRegistroUsuario {
            nombre_usuario: "angel".to_string(),
            nombre_visible: "Angel".to_string(),
            correo: "angel@ejemplo.com".to_string(),
            contrasena: "contrasena-larga".to_string(),
        }
    }

    #[test]
    fn registrar_envia_el_contrato_y_lee_el_201() {
        let (url, peticion) = servidor_falso("201 Created", USUARIO);

        let usuario =
            esperar(ClienteSocialHttp::nuevo(&url).registrar_usuario(&solicitud())).unwrap();

        assert_eq!(usuario.nombre_visible, "Angel");
        let peticion = peticion.recv().unwrap();
        assert!(peticion.starts_with("POST /usuarios "));
        for campo in ["nombre_usuario", "nombre_visible", "correo", "contrasena"] {
            assert!(peticion.contains(&format!("\"{campo}\"")), "falta {campo}");
        }
    }

    #[test]
    fn un_409_conserva_codigo_mensaje_y_campo() {
        let (url, _) = servidor_falso(
            "409 Conflict",
            r#"{"codigo":"correo_duplicado","mensaje":"Ese correo ya está registrado.","campo":"correo"}"#,
        );

        let error =
            esperar(ClienteSocialHttp::nuevo(&url).registrar_usuario(&solicitud())).unwrap_err();

        assert_eq!(
            error,
            ErrorClienteSocial::Rechazada {
                estado: 409,
                codigo: "correo_duplicado".to_string(),
                mensaje: "Ese correo ya está registrado.".to_string(),
                campo: Some("correo".to_string()),
            }
        );
    }

    #[test]
    fn iniciar_sesion_lee_token_y_vencimiento() {
        let (url, peticion) = servidor_falso(
            "200 OK",
            r#"{"token":"abc.def.ghi","vence_en":"2026-11-08T13:00:00Z"}"#,
        );

        let sesion =
            esperar(ClienteSocialHttp::nuevo(&url).iniciar_sesion("angel@ejemplo.com", "clave"))
                .unwrap();

        assert_eq!(sesion.token, "abc.def.ghi");
        assert_eq!(sesion.vence_en, "2026-11-08T13:00:00Z");
        assert!(peticion.recv().unwrap().starts_with("POST /sesiones "));
    }

    #[test]
    fn el_perfil_manda_el_token_como_bearer() {
        let (url, peticion) = servidor_falso("200 OK", USUARIO);

        esperar(ClienteSocialHttp::nuevo(&url).obtener_perfil("abc.def.ghi")).unwrap();

        let peticion = peticion.recv().unwrap();
        assert!(peticion.starts_with("GET /usuarios/yo "));
        assert!(
            peticion
                .to_lowercase()
                .contains("authorization: bearer abc.def.ghi")
        );
    }

    #[test]
    fn un_401_se_reconoce_como_no_autorizado() {
        let (url, _) = servidor_falso(
            "401 Unauthorized",
            r#"{"codigo":"token_vencido","mensaje":"El token de acceso venció."}"#,
        );

        let error = esperar(ClienteSocialHttp::nuevo(&url).obtener_perfil("viejo")).unwrap_err();

        assert!(error.es_no_autorizado());
    }

    #[test]
    fn un_500_es_inesperado() {
        let (url, _) = servidor_falso(
            "500 Internal Server Error",
            r#"{"codigo":"error_interno","mensaje":"Ocurrió un error interno en el servidor."}"#,
        );

        let error = esperar(ClienteSocialHttp::nuevo(&url).obtener_perfil("t")).unwrap_err();

        assert!(matches!(error, ErrorClienteSocial::Inesperada(_)));
    }

    #[test]
    fn la_llamada_autenticada_manda_metodo_ruta_token_y_cuerpo() {
        let (url, peticion) = servidor_falso("201 Created", r#"{"id":"g-1","nombre":"Viaje"}"#);

        let cuerpo = esperar(ClienteSocialHttp::nuevo(&url).llamar_autenticado(
            "abc.def.ghi",
            &PeticionSocial {
                metodo: MetodoHttp::Post,
                ruta: "/grupos".to_string(),
                cuerpo: Some(r#"{"nombre":"Viaje"}"#.to_string()),
            },
        ))
        .unwrap();

        assert_eq!(cuerpo, r#"{"id":"g-1","nombre":"Viaje"}"#);
        let peticion = peticion.recv().unwrap();
        assert!(peticion.starts_with("POST /grupos "));
        assert!(
            peticion
                .to_lowercase()
                .contains("authorization: bearer abc.def.ghi")
        );
        assert!(peticion.ends_with(r#"{"nombre":"Viaje"}"#));
    }

    #[test]
    fn una_respuesta_vacia_es_null() {
        let (url, _) = servidor_falso("204 No Content", "");

        let cuerpo = esperar(ClienteSocialHttp::nuevo(&url).llamar_autenticado(
            "t",
            &PeticionSocial {
                metodo: MetodoHttp::Delete,
                ruta: "/amistades/a-1".to_string(),
                cuerpo: None,
            },
        ))
        .unwrap();

        assert_eq!(cuerpo, "null");
    }

    #[test]
    fn el_404_de_grupo_ajeno_conserva_el_mensaje() {
        let (url, _) = servidor_falso(
            "404 Not Found",
            r#"{"codigo":"grupo_no_encontrado","mensaje":"El grupo no existe."}"#,
        );

        let error = esperar(ClienteSocialHttp::nuevo(&url).llamar_autenticado(
            "t",
            &PeticionSocial {
                metodo: MetodoHttp::Get,
                ruta: "/grupos/g-9".to_string(),
                cuerpo: None,
            },
        ))
        .unwrap_err();

        assert!(matches!(
            error,
            ErrorClienteSocial::Rechazada { estado: 404, .. }
        ));
    }

    #[test]
    fn sin_servidor_es_sin_conexion() {
        // Se reserva un puerto libre y se cierra para que nadie escuche en él.
        let direccion = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();

        let error = esperar(
            ClienteSocialHttp::nuevo(&format!("http://{direccion}"))
                .iniciar_sesion("angel@ejemplo.com", "clave"),
        )
        .unwrap_err();

        assert_eq!(error, ErrorClienteSocial::SinConexion);
    }
}
