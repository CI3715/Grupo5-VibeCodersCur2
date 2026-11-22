use std::sync::Arc;

use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::aplicacion::puertos::{
    EmisorTokens, GeneradorIds, HasherContrasenas, Reloj, RepositorioAmistades, RepositorioGastos,
    RepositorioGrupos, RepositorioMiembros, RepositorioRegistroCambios, RepositorioUsuarios,
};

mod amistades;
mod autenticacion;
mod cambios;
mod error;
mod grupos;
mod ping;
mod sesiones;
mod usuarios;

use amistades::{
    buscar_usuario, eliminar_amistad, invitar_amistad, listar_amistades,
    responder_invitacion_amistad,
};
use ping::ping;

use sesiones::iniciar_sesion;

use usuarios::{obtener_perfil, registrar_usuario};

use grupos::{
    crear_grupo, invitar_a_grupo, listar_grupos, registrar_gasto_grupo, responder_invitacion_grupo,
    ver_grupo,
};

use cambios::obtener_cambios;

/// Dependencias compartidas por los handlers HTTP.
///
/// Axum conoce únicamente estos puertos.
/// Las implementaciones concretas de Postgres,
/// Argon2 y JWT se conectarán en `main.rs`.
pub struct EstadoServidor {
    pub repositorio: Arc<dyn RepositorioUsuarios>,

    /// Repositorio de amistades compartidas.
    pub amistades: Arc<dyn RepositorioAmistades>,

    /// Repositorio de grupos compartidos.
    pub grupos: Arc<dyn RepositorioGrupos>,

    /// Repositorio de miembros e invitaciones.
    pub miembros: Arc<dyn RepositorioMiembros>,

    pub hasher: Arc<dyn HasherContrasenas>,

    pub tokens: Arc<dyn EmisorTokens>,

    pub reloj: Arc<dyn Reloj>,

    pub generador_ids: Arc<dyn GeneradorIds>,

    /// Repositorio de gastos compartidos y sus partes.
    pub gastos: Arc<dyn RepositorioGastos>,

    /// Registro incremental de eventos remotos
    /// disponibles para sincronización.
    pub cambios: Arc<dyn RepositorioRegistroCambios>,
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
        .route("/usuarios", post(registrar_usuario).get(buscar_usuario))
        // Perfil propio.
        // UsuarioAutenticado exige un Bearer válido.
        .route("/usuarios/yo", get(obtener_perfil))
        // Inicio de sesión y emisión del token temporal.
        .route("/sesiones", post(iniciar_sesion))
        // Amistades e invitaciones.
        .route("/amistades", post(invitar_amistad).get(listar_amistades))
        .route(
            "/amistades/{id}/respuesta",
            post(responder_invitacion_amistad),
        )
        .route("/amistades/{id}", delete(eliminar_amistad))
        // Grupos del usuario e invitaciones pendientes.
        .route("/grupos", post(crear_grupo).get(listar_grupos))
        // El administrador invita a un amigo.
        .route("/grupos/{id}/miembros", post(invitar_a_grupo))
        // El invitado acepta o rechaza su invitación.
        .route(
            "/grupos/{id}/miembros/yo/respuesta",
            post(responder_invitacion_grupo),
        )
        // Vista completa del grupo.
        .route("/grupos/{id}", get(ver_grupo))
        // Registro de gastos compartidos.
        .route("/grupos/{id}/gastos", post(registrar_gasto_grupo))
        .route("/cambios", get(obtener_cambios))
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
        RepositorioAmistadesFalso, RepositorioGastosFalso, RepositorioGruposFalso,
        RepositorioMiembrosFalso, RepositorioRegistroCambiosFalso, RepositorioUsuariosMemoria,
    };

    use super::{EstadoServidor, crear_router_con_estado};

    /// Construye un servidor completamente en memoria.
    ///
    /// No usa Postgres, Argon2 ni JWT reales.
    fn router_prueba() -> axum::Router {
        let estado = EstadoServidor {
            repositorio: Arc::new(RepositorioUsuariosMemoria::nuevo()),

            amistades: Arc::new(RepositorioAmistadesFalso::nuevo()),

            grupos: Arc::new(RepositorioGruposFalso::nuevo()),

            miembros: Arc::new(RepositorioMiembrosFalso::nuevo()),

            gastos: Arc::new(RepositorioGastosFalso::nuevo()),

            cambios: Arc::new(RepositorioRegistroCambiosFalso::nuevo()),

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

    #[cfg(test)]
    mod pruebas_http {
        use std::sync::Arc;

        use axum::{
            Router,
            body::{Body, to_bytes},
            http::{Request, StatusCode, header::AUTHORIZATION},
        };
        use tower::ServiceExt;

        use crate::aplicacion::{
            fakes::{
                EmisorTokensFalso, GeneradorIdsFalso, HasherContrasenasFalso, RelojFalso,
                RepositorioAmistadesFalso, RepositorioGastosFalso, RepositorioGruposFalso,
                RepositorioMiembrosFalso, RepositorioRegistroCambiosFalso,
                RepositorioUsuariosMemoria,
            },
            puertos::EmisorTokens,
        };

        use super::{EstadoServidor, crear_router_con_estado};

        const CONTRASENA: &str = "supersecreta123";
        const AHORA: &str = "2026-11-07T15:00:00Z";

        struct ContextoPrueba {
            app: Router,
            tokens: Arc<EmisorTokensFalso>,
        }

        fn contexto_prueba() -> ContextoPrueba {
            let tokens = Arc::new(EmisorTokensFalso::nuevo(60));
            let estado = EstadoServidor {
                repositorio: Arc::new(RepositorioUsuariosMemoria::nuevo()),

                amistades: Arc::new(RepositorioAmistadesFalso::nuevo()),

                grupos: Arc::new(RepositorioGruposFalso::nuevo()),

                miembros: Arc::new(RepositorioMiembrosFalso::nuevo()),

                gastos: Arc::new(RepositorioGastosFalso::nuevo()),

                cambios: Arc::new(RepositorioRegistroCambiosFalso::nuevo()),

                hasher: Arc::new(HasherContrasenasFalso::nuevo()),

                tokens: tokens.clone(),

                reloj: Arc::new(RelojFalso::nuevo(AHORA)),

                generador_ids: Arc::new(GeneradorIdsFalso::nuevo(
                    (1..=10).map(|id| format!("usuario-{id}")).collect(),
                )),
            };

            ContextoPrueba {
                app: crear_router_con_estado(estado),
                tokens,
            }
        }

        fn peticion_json(metodo: &str, ruta: &str, cuerpo: String) -> Request<Body> {
            Request::builder()
                .method(metodo)
                .uri(ruta)
                .header("content-type", "application/json")
                .body(Body::from(cuerpo))
                .unwrap()
        }

        fn peticion_json_autenticada(
            metodo: &str,
            ruta: &str,
            cuerpo: String,
            token: &str,
        ) -> Request<Body> {
            Request::builder()
                .method(metodo)
                .uri(ruta)
                .header("content-type", "application/json")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(cuerpo))
                .unwrap()
        }

        fn peticion_registro(
            nombre_usuario: &str,
            correo: &str,
            contrasena: &str,
        ) -> Request<Body> {
            peticion_json(
                "POST",
                "/usuarios",
                format!(
                    r#"{{"nombre_usuario":"{nombre_usuario}","nombre_visible":"Daniela","correo":"{correo}","contrasena":"{contrasena}"}}"#
                ),
            )
        }

        fn peticion_inicio_sesion(correo: &str, contrasena: &str) -> Request<Body> {
            peticion_json(
                "POST",
                "/sesiones",
                format!(r#"{{"correo":"{correo}","contrasena":"{contrasena}"}}"#),
            )
        }

        async fn enviar(app: Router, peticion: Request<Body>) -> (StatusCode, String) {
            let respuesta = app.oneshot(peticion).await.unwrap();
            let estado = respuesta.status();
            let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();
            (estado, String::from_utf8(cuerpo.to_vec()).unwrap())
        }

        fn comprobar_que_no_expone_contrasena(cuerpo: &str) {
            assert!(
                !cuerpo.contains(CONTRASENA),
                "la respuesta expuso la contraseña"
            );
            assert!(!cuerpo.contains("hash_contrasena"));
        }

        async fn registrar_usuario(app: &Router) {
            let (estado, cuerpo) = enviar(
                app.clone(),
                peticion_registro("daniela", "daniela@ejemplo.com", CONTRASENA),
            )
            .await;
            assert_eq!(estado, StatusCode::CREATED);
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn flujo_http_de_amistad_no_expone_correos_y_respeta_estados() {
            let contexto = contexto_prueba();
            for (username, email) in [("ana", "ana@ejemplo.com"), ("beto", "beto@ejemplo.com")] {
                let (estado, _) = enviar(
                    contexto.app.clone(),
                    peticion_registro(username, email, CONTRASENA),
                )
                .await;
                assert_eq!(estado, StatusCode::CREATED);
            }

            let token_ana = contexto
                .tokens
                .emitir("usuario-1", AHORA)
                .expect("debe emitir token para Ana")
                .token;
            let token_beto = contexto
                .tokens
                .emitir("usuario-2", AHORA)
                .expect("debe emitir token para Beto")
                .token;

            let (estado, cuerpo) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "GET",
                    "/usuarios?usuario=beto",
                    String::new(),
                    &token_ana,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::OK);
            assert!(cuerpo.contains(r#""nombre_usuario":"beto""#));
            assert!(!cuerpo.contains("correo"));

            let (estado, _) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "GET",
                    "/usuarios?usuario=bet",
                    String::new(),
                    &token_ana,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::NOT_FOUND);

            let (estado, _) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "POST",
                    "/amistades",
                    r#"{"nombre_usuario":"ana"}"#.to_string(),
                    &token_ana,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::BAD_REQUEST);

            let (estado, cuerpo) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "POST",
                    "/amistades",
                    r#"{"nombre_usuario":"beto"}"#.to_string(),
                    &token_ana,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::CREATED);
            let amistad_id =
                serde_json::from_str::<serde_json::Value>(&cuerpo).unwrap()["amistad_id"]
                    .as_str()
                    .unwrap()
                    .to_string();

            let (estado, _) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "POST",
                    "/amistades",
                    r#"{"nombre_usuario":"ana"}"#.to_string(),
                    &token_beto,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::CONFLICT);

            let ruta_respuesta = format!("/amistades/{amistad_id}/respuesta");
            let (estado, _) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "POST",
                    &ruta_respuesta,
                    r#"{"aceptar":true}"#.to_string(),
                    &token_ana,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::FORBIDDEN);

            let (estado, _) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "POST",
                    &ruta_respuesta,
                    r#"{"aceptar":true}"#.to_string(),
                    &token_beto,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::OK);

            let (estado, _) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada(
                    "POST",
                    &ruta_respuesta,
                    r#"{"aceptar":true}"#.to_string(),
                    &token_beto,
                ),
            )
            .await;
            assert_eq!(estado, StatusCode::CONFLICT);

            let (estado, cuerpo) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada("GET", "/amistades", String::new(), &token_ana),
            )
            .await;
            assert_eq!(estado, StatusCode::OK);
            assert!(cuerpo.contains(r#""nombre_usuario":"beto""#));
            assert!(!cuerpo.contains("correo"));

            let ruta_eliminar = format!("/amistades/{amistad_id}");
            let (estado, cuerpo) = enviar(
                contexto.app.clone(),
                peticion_json_autenticada("DELETE", &ruta_eliminar, String::new(), &token_ana),
            )
            .await;
            assert_eq!(estado, StatusCode::NO_CONTENT);
            assert!(cuerpo.is_empty());

            let (estado, _) = enviar(
                contexto.app,
                peticion_json_autenticada("DELETE", &ruta_eliminar, String::new(), &token_beto),
            )
            .await;
            assert_eq!(estado, StatusCode::NOT_FOUND);
        }

        #[tokio::test]
        async fn registro_valido_responde_201_sin_devolver_la_contrasena() {
            let contexto = contexto_prueba();
            let (estado, cuerpo) = enviar(
                contexto.app,
                peticion_registro("daniela", "daniela@ejemplo.com", CONTRASENA),
            )
            .await;

            assert_eq!(estado, StatusCode::CREATED);
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn nombre_de_usuario_duplicado_responde_409_e_indica_el_campo() {
            let contexto = contexto_prueba();
            registrar_usuario(&contexto.app).await;

            let (estado, cuerpo) = enviar(
                contexto.app,
                peticion_registro("daniela", "otra@ejemplo.com", CONTRASENA),
            )
            .await;

            assert_eq!(estado, StatusCode::CONFLICT);
            assert!(cuerpo.contains(r#""campo":"nombre_usuario""#));
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn correo_duplicado_ignorando_mayusculas_responde_409_e_indica_el_campo() {
            let contexto = contexto_prueba();
            registrar_usuario(&contexto.app).await;

            let (estado, cuerpo) = enviar(
                contexto.app,
                peticion_registro("daniela_dos", "DANIELA@EJEMPLO.COM", CONTRASENA),
            )
            .await;

            assert_eq!(estado, StatusCode::CONFLICT);
            assert!(cuerpo.contains(r#""campo":"correo""#));
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn contrasena_corta_responde_400_e_indica_el_campo() {
            let contexto = contexto_prueba();
            let (estado, cuerpo) = enviar(
                contexto.app,
                peticion_registro("daniela", "daniela@ejemplo.com", "corta"),
            )
            .await;

            assert_eq!(estado, StatusCode::BAD_REQUEST);
            assert!(cuerpo.contains(r#""campo":"contrasena""#));
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn correo_mal_formado_responde_400_e_indica_el_campo() {
            let contexto = contexto_prueba();
            let (estado, cuerpo) = enviar(
                contexto.app,
                peticion_registro("daniela", "no-es-un-correo", CONTRASENA),
            )
            .await;

            assert_eq!(estado, StatusCode::BAD_REQUEST);
            assert!(cuerpo.contains(r#""campo":"correo""#));
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn inicio_de_sesion_incorrecto_usa_el_mismo_mensaje_exista_o_no_el_usuario() {
            let contexto = contexto_prueba();
            registrar_usuario(&contexto.app).await;

            let (estado_usuario_existente, cuerpo_usuario_existente) = enviar(
                contexto.app.clone(),
                peticion_inicio_sesion("daniela@ejemplo.com", "incorrecta123"),
            )
            .await;
            let (estado_usuario_inexistente, cuerpo_usuario_inexistente) = enviar(
                contexto.app,
                peticion_inicio_sesion("nadie@ejemplo.com", "incorrecta123"),
            )
            .await;

            assert_eq!(estado_usuario_existente, StatusCode::UNAUTHORIZED);
            assert_eq!(estado_usuario_inexistente, StatusCode::UNAUTHORIZED);
            assert_eq!(cuerpo_usuario_existente, cuerpo_usuario_inexistente);
            assert!(cuerpo_usuario_existente.contains("Correo o contraseña incorrectos."));
            comprobar_que_no_expone_contrasena(&cuerpo_usuario_existente);
        }

        #[tokio::test]
        async fn inicio_de_sesion_valido_no_devuelve_la_contrasena() {
            let contexto = contexto_prueba();
            registrar_usuario(&contexto.app).await;

            let (estado, cuerpo) = enviar(
                contexto.app,
                peticion_inicio_sesion("DANIELA@EJEMPLO.COM", CONTRASENA),
            )
            .await;

            assert_eq!(estado, StatusCode::OK);
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn perfil_con_token_valido_responde_200_sin_devolver_la_contrasena() {
            let contexto = contexto_prueba();
            registrar_usuario(&contexto.app).await;
            let token = contexto
                .tokens
                .emitir("usuario-1", AHORA)
                .expect("debe emitir un token de prueba")
                .token;
            let peticion = Request::builder()
                .method("GET")
                .uri("/usuarios/yo")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap();

            let (estado, cuerpo) = enviar(contexto.app, peticion).await;

            assert_eq!(estado, StatusCode::OK);
            assert!(cuerpo.contains(r#""nombre_visible":"Daniela""#));
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn perfil_sin_token_responde_401() {
            let contexto = contexto_prueba();
            let peticion = Request::builder()
                .method("GET")
                .uri("/usuarios/yo")
                .body(Body::empty())
                .unwrap();

            let (estado, cuerpo) = enviar(contexto.app, peticion).await;

            assert_eq!(estado, StatusCode::UNAUTHORIZED);
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn perfil_con_token_alterado_responde_401() {
            let contexto = contexto_prueba();
            let peticion = Request::builder()
                .method("GET")
                .uri("/usuarios/yo")
                .header(AUTHORIZATION, "Bearer token-alterado")
                .body(Body::empty())
                .unwrap();

            let (estado, cuerpo) = enviar(contexto.app, peticion).await;

            assert_eq!(estado, StatusCode::UNAUTHORIZED);
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn perfil_con_token_vencido_responde_401() {
            let contexto = contexto_prueba();
            let token = contexto
                .tokens
                .emitir("usuario-1", "2026-11-07T14:00:00Z")
                .expect("debe emitir un token de prueba")
                .token;
            let peticion = Request::builder()
                .method("GET")
                .uri("/usuarios/yo")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap();

            let (estado, cuerpo) = enviar(contexto.app, peticion).await;

            assert_eq!(estado, StatusCode::UNAUTHORIZED);
            comprobar_que_no_expone_contrasena(&cuerpo);
        }

        #[tokio::test]
        async fn cambios_sin_token_devuelve_401() {
            let estado = EstadoServidor {
                repositorio: Arc::new(RepositorioUsuariosMemoria::nuevo()),

                amistades: Arc::new(RepositorioAmistadesFalso::nuevo()),

                grupos: Arc::new(RepositorioGruposFalso::nuevo()),

                miembros: Arc::new(RepositorioMiembrosFalso::nuevo()),

                gastos: Arc::new(RepositorioGastosFalso::nuevo()),

                cambios: Arc::new(RepositorioRegistroCambiosFalso::nuevo()),

                hasher: Arc::new(HasherContrasenasFalso::nuevo()),

                tokens: Arc::new(EmisorTokensFalso::nuevo(60)),

                reloj: Arc::new(RelojFalso::nuevo(AHORA)),

                generador_ids: Arc::new(GeneradorIdsFalso::nuevo(
                    (1..=10).map(|id| format!("usuario-{id}")).collect(),
                )),
            };

            let app = crear_router_con_estado(estado);

            let respuesta = app
                .oneshot(
                    Request::builder()
                        .method("GET")
                        .uri("/cambios?desde=0")
                        // Deliberadamente NO enviamos
                        // Authorization.
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(respuesta.status(), StatusCode::UNAUTHORIZED);

            let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

            let json: serde_json::Value = serde_json::from_slice(&cuerpo).unwrap();

            assert_eq!(json["codigo"], "token_ausente");

            assert_eq!(json["mensaje"], "Se requiere un token de acceso.");
        }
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
