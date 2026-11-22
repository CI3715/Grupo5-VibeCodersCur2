use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use serde_json::Value;

/// Mismo limite que el extractor `Json` de Axum.
const LIMITE_CUERPO: usize = 2 * 1024 * 1024;
const OCULTO: &str = "***";

/// Recibe cada linea del registro.
pub type DestinoRegistro = Arc<dyn Fn(String) + Send + Sync>;

/// Registra metodo, ruta y cuerpo de cada peticion, sin contrasenas ni tokens.
/// Los encabezados no se registran: el token nunca aparece.
pub fn con_registro_de_peticiones(router: Router, destino: DestinoRegistro) -> Router {
    router.layer(middleware::from_fn_with_state(destino, registrar))
}

async fn registrar(
    State(destino): State<DestinoRegistro>,
    peticion: Request,
    siguiente: Next,
) -> Response {
    let (partes, cuerpo) = peticion.into_parts();
    let Ok(cuerpo) = to_bytes(cuerpo, LIMITE_CUERPO).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };

    let ruta = partes
        .uri
        .path_and_query()
        .map_or(partes.uri.path(), |ruta| ruta.as_str());
    destino(linea(partes.method.as_str(), ruta, &cuerpo));

    // La ruta recibe el cuerpo original
    siguiente
        .run(Request::from_parts(partes, Body::from(cuerpo)))
        .await
}

fn linea(metodo: &str, ruta: &str, cuerpo: &[u8]) -> String {
    if cuerpo.is_empty() {
        return format!("{metodo} {ruta}");
    }
    match serde_json::from_slice::<Value>(cuerpo) {
        Ok(mut json) => {
            ocultar_secretos(&mut json);
            format!("{metodo} {ruta} {json}")
        }
        // No se sabe que trae: solo el tamano
        Err(_) => format!("{metodo} {ruta} <cuerpo no JSON, {} bytes>", cuerpo.len()),
    }
}

fn ocultar_secretos(valor: &mut Value) {
    match valor {
        Value::Object(campos) => {
            for (clave, valor) in campos.iter_mut() {
                if es_secreto(clave) {
                    *valor = Value::String(OCULTO.to_string());
                } else {
                    ocultar_secretos(valor);
                }
            }
        }
        Value::Array(elementos) => elementos.iter_mut().for_each(ocultar_secretos),
        _ => {}
    }
}

fn es_secreto(clave: &str) -> bool {
    let clave = clave.to_lowercase();
    ["contrasena", "contraseña", "password", "token"]
        .iter()
        .any(|secreto| clave.contains(secreto))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use axum::http::header::AUTHORIZATION;
    use axum::routing::{get, post};
    use tower::ServiceExt;

    use super::*;

    /// Router de prueba: devuelve el cuerpo que le llego.
    fn router_con_registro() -> (Router, Arc<Mutex<Vec<String>>>) {
        let lineas = Arc::new(Mutex::new(Vec::new()));
        let capturadas = Arc::clone(&lineas);
        let destino: DestinoRegistro =
            Arc::new(move |linea| capturadas.lock().unwrap().push(linea));

        let router = Router::new()
            .route("/sesiones", post(eco))
            .route("/grupos/{id}/gastos", post(eco))
            .route("/cambios", get(|| async { "[]" }));

        (con_registro_de_peticiones(router, destino), lineas)
    }

    async fn eco(cuerpo: String) -> String {
        cuerpo
    }

    async fn enviar(router: Router, peticion: Request) -> (StatusCode, String) {
        let respuesta = router.oneshot(peticion).await.unwrap();
        let estado = respuesta.status();
        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();
        (estado, String::from_utf8(cuerpo.to_vec()).unwrap())
    }

    fn post_json(ruta: &str, cuerpo: &str) -> Request {
        Request::post(ruta)
            .header("content-type", "application/json")
            .body(Body::from(cuerpo.to_string()))
            .unwrap()
    }

    #[tokio::test]
    async fn registra_metodo_ruta_y_cuerpo() {
        let (router, lineas) = router_con_registro();
        let gasto = r#"{"concepto":"Cena","monto":"60.00","pagador":"beto"}"#;

        let (estado, recibido) = enviar(router, post_json("/grupos/g-1/gastos", gasto)).await;

        assert_eq!(estado, StatusCode::OK);
        assert_eq!(recibido, gasto);
        assert_eq!(
            *lineas.lock().unwrap(),
            [r#"POST /grupos/g-1/gastos {"concepto":"Cena","monto":"60.00","pagador":"beto"}"#]
        );
    }

    #[tokio::test]
    async fn oculta_contrasenas_y_tokens() {
        let (router, lineas) = router_con_registro();
        let cuerpo = r#"{"correo":"beto@ejemplo.com","contrasena":"supersecreta123",
            "datos":{"refresh_token":"abc.def"},"lista":[{"Password":"otra"}]}"#;

        let (_, recibido) = enviar(router, post_json("/sesiones", cuerpo)).await;

        // La ruta recibe todo; el registro no
        assert_eq!(recibido, cuerpo);
        let linea = lineas.lock().unwrap()[0].clone();
        assert_eq!(
            linea,
            r#"POST /sesiones {"contrasena":"***","correo":"beto@ejemplo.com","datos":{"refresh_token":"***"},"lista":[{"Password":"***"}]}"#
        );
        for secreto in ["supersecreta123", "abc.def", "otra"] {
            assert!(!linea.contains(secreto), "{linea}");
        }
    }

    #[tokio::test]
    async fn no_registra_el_token_del_encabezado() {
        let (router, lineas) = router_con_registro();
        let peticion = Request::get("/cambios?desde=0")
            .header(AUTHORIZATION, "Bearer token.secreto.jwt")
            .body(Body::empty())
            .unwrap();

        let (estado, _) = enviar(router, peticion).await;

        assert_eq!(estado, StatusCode::OK);
        assert_eq!(*lineas.lock().unwrap(), ["GET /cambios?desde=0"]);
    }

    #[tokio::test]
    async fn un_cuerpo_que_no_es_json_no_se_muestra() {
        let (router, lineas) = router_con_registro();

        let (_, recibido) = enviar(router, post_json("/sesiones", "contrasena=secreta")).await;

        assert_eq!(recibido, "contrasena=secreta");
        assert_eq!(
            *lineas.lock().unwrap(),
            ["POST /sesiones <cuerpo no JSON, 18 bytes>"]
        );
    }

    #[tokio::test]
    async fn rechaza_un_cuerpo_demasiado_grande() {
        let (router, lineas) = router_con_registro();
        let enorme = "a".repeat(LIMITE_CUERPO + 1);

        let (estado, _) = enviar(router, post_json("/sesiones", &enorme)).await;

        assert_eq!(estado, StatusCode::PAYLOAD_TOO_LARGE);
        assert!(lineas.lock().unwrap().is_empty());
    }
}
