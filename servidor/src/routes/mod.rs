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
