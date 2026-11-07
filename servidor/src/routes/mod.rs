use std::sync::Arc;

use axum::{
    Router,
    routing::{get, post},
};

use crate::aplicacion::puertos::{
    EmisorTokens, GeneradorIds, HasherContrasenas, Reloj, RepositorioUsuarios,
};

mod autenticacion;
mod error;
mod ping;
mod sesiones;
mod usuarios;

use ping::ping;
use sesiones::iniciar_sesion;
use usuarios::{obtener_perfil, registrar_usuario};

/// Dependencias compartidas por los handlers HTTP.
///
/// Axum conoce únicamente estos puertos.
/// Las implementaciones concretas de Postgres,
/// Argon2 y JWT se conectarán en `main.rs`.
pub struct EstadoServidor {
    pub repositorio: Arc<dyn RepositorioUsuarios>,

    pub hasher: Arc<dyn HasherContrasenas>,

    pub tokens: Arc<dyn EmisorTokens>,

    pub reloj: Arc<dyn Reloj>,

    pub generador_ids: Arc<dyn GeneradorIds>,
}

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

/// Construye el router completo de autenticación
/// cuando las dependencias reales están disponibles.
///
/// José también podrá utilizar esta función con
/// implementaciones de prueba para sus tests HTTP.
pub fn crear_router_con_estado(estado: EstadoServidor) -> Router {
    Router::new()
        .route("/", get(inicio))
        .route("/ping", get(ping))
        // registro de usuarios.
        .route("/usuarios", post(registrar_usuario))
        // Perfil propio.
        // UsuarioAutenticado exige un Bearer válido.
        .route("/usuarios/yo", get(obtener_perfil))
        // Inicio de sesión y emisión del token temporal.
        .route("/sesiones", post(iniciar_sesion))
        .with_state(Arc::new(estado))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };

    use tower::ServiceExt;

    use crate::aplicacion::fakes::{
        EmisorTokensFalso, GeneradorIdsFalso, HasherContrasenasFalso, RelojFalso,
        RepositorioUsuariosMemoria,
    };

    use super::{EstadoServidor, crear_router_con_estado};

    /// Construye un servidor completamente en memoria.
    ///
    /// No usa Postgres, Argon2 ni JWT reales.
    fn router_prueba() -> axum::Router {
        let estado = EstadoServidor {
            repositorio: Arc::new(RepositorioUsuariosMemoria::nuevo()),

            hasher: Arc::new(HasherContrasenasFalso::nuevo()),

            tokens: Arc::new(EmisorTokensFalso::nuevo(60)),

            reloj: Arc::new(RelojFalso::nuevo("2026-11-07T15:00:00Z")),

            // Solo el primer registro válido consume un ID.
            generador_ids: Arc::new(GeneradorIdsFalso::nuevo(vec![
                "usuario-1".to_string(),
                "usuario-2".to_string(),
            ])),
        };

        crear_router_con_estado(estado)
    }

    /// Construye la petición JSON utilizada para
    /// registrar a Daniela durante las pruebas.
    fn peticion_registro() -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri("/usuarios")
            .header("content-type", "application/json")
            .body(Body::from(
                r#"{
                    "nombre_usuario": "daniela",
                    "nombre_visible": "Daniela",
                    "correo": "daniela@ejemplo.com",
                    "contrasena": "supersecreta123"
                }"#,
            ))
            .unwrap()
    }

    #[tokio::test]
    async fn post_usuarios_responde_201() {
        let app = router_prueba();

        let respuesta = app.oneshot(peticion_registro()).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::CREATED);
    }

    #[tokio::test]
    async fn post_usuarios_duplicado_responde_409() {
        let app = router_prueba();

        // Primer registro.
        let primera = app.clone().oneshot(peticion_registro()).await.unwrap();

        assert_eq!(primera.status(), StatusCode::CREATED);

        // El mismo nombre/correo ya existe.
        let segunda = app.oneshot(peticion_registro()).await.unwrap();

        assert_eq!(segunda.status(), StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn post_sesiones_con_credenciales_validas_responde_200() {
        let app = router_prueba();

        // Primero necesitamos registrar al usuario.
        let registro = app.clone().oneshot(peticion_registro()).await.unwrap();

        assert_eq!(registro.status(), StatusCode::CREATED);

        let login = Request::builder()
            .method("POST")
            .uri("/sesiones")
            .header("content-type", "application/json")
            .body(Body::from(
                r#"{
                    "correo": "DANIELA@EJEMPLO.COM",
                    "contrasena": "supersecreta123"
                }"#,
            ))
            .unwrap();

        let respuesta = app.oneshot(login).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn post_sesiones_con_credenciales_incorrectas_responde_401() {
        let app = router_prueba();

        let login = Request::builder()
            .method("POST")
            .uri("/sesiones")
            .header("content-type", "application/json")
            .body(Body::from(
                r#"{
                    "correo": "noexiste@ejemplo.com",
                    "contrasena": "incorrecta123"
                }"#,
            ))
            .unwrap();

        let respuesta = app.oneshot(login).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn get_usuarios_yo_sin_token_responde_401() {
        let app = router_prueba();

        let peticion = Request::builder()
            .method("GET")
            .uri("/usuarios/yo")
            .body(Body::empty())
            .unwrap();

        let respuesta = app.oneshot(peticion).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::UNAUTHORIZED);
    }
}
