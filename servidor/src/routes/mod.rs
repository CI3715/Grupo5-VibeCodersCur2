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
mod registro_peticiones;
mod sesiones;
mod usuarios;

pub use registro_peticiones::{DestinoRegistro, con_registro_de_peticiones};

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
            RepositorioMiembrosFalso, RepositorioRegistroCambiosFalso, RepositorioUsuariosMemoria,
        },
        puertos::EmisorTokens,
    };

    use super::{EstadoServidor, crear_router_con_estado};

    const AHORA: &str = "2026-11-07T15:00:00Z";

    /// Contexto utilizado por las pruebas HTTP.
    ///
    /// Mantiene el router y el emisor de tokens para
    /// poder crear sesiones válidas durante las pruebas.
    struct ContextoPrueba {
        app: Router,
        tokens: Arc<EmisorTokensFalso>,
    }

    /// Construye un servidor completamente en memoria.
    ///
    /// No utiliza Postgres ni servicios externos.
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

    async fn enviar(app: Router, peticion: Request<Body>) -> (StatusCode, String) {
        let respuesta = app.oneshot(peticion).await.unwrap();

        let estado = respuesta.status();

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        (estado, String::from_utf8(cuerpo.to_vec()).unwrap())
    }

    /// GET /cambios exige autenticación.
    #[tokio::test]
    async fn cambios_sin_token_devuelve_401() {
        let contexto = contexto_prueba();

        let peticion = Request::builder()
            .method("GET")
            .uri("/cambios?desde=0")
            .body(Body::empty())
            .unwrap();

        let respuesta = contexto.app.oneshot(peticion).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::UNAUTHORIZED);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: serde_json::Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "token_ausente");

        assert_eq!(json["mensaje"], "Se requiere un token de acceso.");
    }

    /// Un usuario autenticado puede consultar
    /// correctamente su registro de cambios.
    #[tokio::test]
    async fn cambios_con_token_valido_devuelve_200_y_contrato_correcto() {
        let contexto = contexto_prueba();

        let token = contexto
            .tokens
            .emitir("usuario-1", AHORA)
            .expect("debe emitir un token de prueba")
            .token;

        let peticion = Request::builder()
            .method("GET")
            .uri("/cambios?desde=0")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();

        let respuesta = contexto.app.oneshot(peticion).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::OK);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: serde_json::Value = serde_json::from_slice(&cuerpo).unwrap();

        // El repositorio falso comienza vacío.
        assert_eq!(json["eventos"].as_array().unwrap().len(), 0);

        assert_eq!(json["cursor"], 0);

        assert_eq!(json["hay_mas"], false);
    }

    /// Si no existen cambios nuevos, el servidor
    /// debe conservar el cursor enviado por el cliente.
    #[tokio::test]
    async fn cambios_sin_eventos_conserva_el_cursor_solicitado() {
        let contexto = contexto_prueba();

        let token = contexto
            .tokens
            .emitir("usuario-1", AHORA)
            .expect("debe emitir un token de prueba")
            .token;

        let peticion = Request::builder()
            .method("GET")
            .uri("/cambios?desde=27")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();

        let respuesta = contexto.app.oneshot(peticion).await.unwrap();

        assert_eq!(respuesta.status(), StatusCode::OK);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: serde_json::Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["eventos"].as_array().unwrap().len(), 0);

        assert_eq!(json["cursor"], 27);

        assert_eq!(json["hay_mas"], false);
    }

    #[tokio::test]
    async fn registro_de_gasto_es_idempotente_por_http() {
        let contexto = contexto_prueba();

        // ========================================================
        // 1. Registramos el usuario que realizará toda la prueba.
        // ========================================================

        let registro = Request::builder()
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
            .unwrap();

        let (estado, _) = enviar(contexto.app.clone(), registro).await;

        assert_eq!(estado, StatusCode::CREATED);

        // El primer usuario generado por el contexto
        // de prueba recibe el identificador usuario-1.
        let token = contexto
            .tokens
            .emitir("usuario-1", AHORA)
            .expect("debe emitir un token válido")
            .token;

        // ========================================================
        // 2. Creamos un grupo.
        // ========================================================

        let crear_grupo = Request::builder()
            .method("POST")
            .uri("/grupos")
            .header("content-type", "application/json")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::from(
                r#"{
                        "nombre": "Viaje",
                        "descripcion": "Grupo de prueba",
                        "moneda": "USD",
                        "fecha_actividad": "2026-11-07"
                    }"#,
            ))
            .unwrap();

        let (estado_grupo, cuerpo_grupo) = enviar(contexto.app.clone(), crear_grupo).await;

        assert_eq!(estado_grupo, StatusCode::CREATED);

        let grupo_json: serde_json::Value = serde_json::from_str(&cuerpo_grupo).unwrap();

        let grupo_id = grupo_json["id"]
            .as_str()
            .expect("el grupo debe devolver su id")
            .to_string();

        let ruta_gastos = format!("/grupos/{grupo_id}/gastos");

        // ========================================================
        // 3. Primera petición:
        //    clave A + cuerpo X -> 201 CREATED.
        // ========================================================

        let cuerpo_original = r#"{
                "concepto": "Hotel",
                "monto": "100.00",
                "fecha": "2026-11-07",
                "pagador": "daniela",
                "regla": {
                    "tipo": "iguales",
                    "participantes": [
                        {
                            "usuario": "daniela",
                            "valor": null
                        }
                    ]
                }
            }"#;

        let primera = Request::builder()
            .method("POST")
            .uri(&ruta_gastos)
            .header("content-type", "application/json")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header("Idempotency-Key", "operacion-gasto-001")
            .body(Body::from(cuerpo_original))
            .unwrap();

        let (estado_primera, cuerpo_primera) = enviar(contexto.app.clone(), primera).await;

        assert_eq!(
            estado_primera,
            StatusCode::CREATED,
            "respuesta inesperada al crear el primer gasto: {cuerpo_primera}"
        );

        let gasto_primero: serde_json::Value = serde_json::from_str(&cuerpo_primera).unwrap();

        let gasto_id = gasto_primero["id"]
            .as_str()
            .expect("el gasto debe devolver su id")
            .to_string();

        // ========================================================
        // 4. Repetimos exactamente la misma operación:
        //    clave A + cuerpo X -> 200 OK.
        // ========================================================

        let segunda = Request::builder()
            .method("POST")
            .uri(&ruta_gastos)
            .header("content-type", "application/json")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header("Idempotency-Key", "operacion-gasto-001")
            .body(Body::from(cuerpo_original))
            .unwrap();

        let (estado_segunda, cuerpo_segunda) = enviar(contexto.app.clone(), segunda).await;

        assert_eq!(estado_segunda, StatusCode::OK);

        let gasto_segundo: serde_json::Value = serde_json::from_str(&cuerpo_segunda).unwrap();

        // El reintento debe devolver exactamente
        // el gasto que ya había sido creado.
        assert_eq!(gasto_segundo["id"], gasto_id);

        // ========================================================
        // 5. Reutilizamos la misma clave con otros datos:
        //    clave A + cuerpo Y -> 409 CONFLICT.
        // ========================================================

        let cuerpo_distinto = r#"{
                "concepto": "Restaurante",
                "monto": "100.00",
                "fecha": "2026-11-07",
                "pagador": "daniela",
                "regla": {
                    "tipo": "iguales",
                    "participantes": [
                        {
                            "usuario": "daniela",
                            "valor": null
                        }
                    ]
                }
            }"#;

        let tercera = Request::builder()
            .method("POST")
            .uri(&ruta_gastos)
            .header("content-type", "application/json")
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header("Idempotency-Key", "operacion-gasto-001")
            .body(Body::from(cuerpo_distinto))
            .unwrap();

        let (estado_tercera, cuerpo_tercera) = enviar(contexto.app.clone(), tercera).await;

        assert_eq!(estado_tercera, StatusCode::CONFLICT);

        let error: serde_json::Value = serde_json::from_str(&cuerpo_tercera).unwrap();

        assert_eq!(error["codigo"], "idempotency_key_reutilizada");

        // ========================================================
        // 6. Verificamos por HTTP que solo exista UN gasto.
        // ========================================================

        let consultar_grupo = Request::builder()
            .method("GET")
            .uri(format!("/grupos/{grupo_id}"))
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();

        let (estado_consulta, cuerpo_consulta) =
            enviar(contexto.app.clone(), consultar_grupo).await;

        assert_eq!(estado_consulta, StatusCode::OK);

        let grupo: serde_json::Value = serde_json::from_str(&cuerpo_consulta).unwrap();

        let gastos = grupo["gastos"]
            .as_array()
            .expect("GET /grupos/{id} debe devolver gastos");

        assert_eq!(
            gastos.len(),
            1,
            "los reintentos idempotentes no deben duplicar el gasto"
        );

        assert_eq!(gastos[0]["id"], gasto_id);
    }
}
