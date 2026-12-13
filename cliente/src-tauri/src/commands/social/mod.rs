//! Comandos Tauri de lo compartido (Entrega 6): amistades, grupos y gastos de
//! grupo, más `previsualizar_division`.
//!
//! La validación y las llamadas al servidor viven en `logica`, para poder
//! probarlas sin el runtime de Tauri.

mod logica;

pub(crate) use logica::previsualizar_division_en;
pub use logica::{ParteDto, ParticipanteDto, ReglaDto};

use aplicacion::puertos::MetodoHttp;
use serde_json::{Value, json};
use tauri::State;

use super::sesion::ErrorSesionDto;
use crate::composicion::ServiciosSesion;

// --- Amistades -------------------------------------------------------------

/// Búsqueda por nombre de usuario exacto. El servidor nunca devuelve el correo.
#[tauri::command(rename_all = "snake_case")]
pub async fn buscar_usuario(
    sesion: State<'_, ServiciosSesion>,
    nombre_usuario: String,
) -> Result<Value, ErrorSesionDto> {
    logica::con_sesion(
        &sesion,
        logica::peticion(
            MetodoHttp::Get,
            logica::ruta_buscar_usuario(nombre_usuario.trim()),
            None,
        ),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn invitar_amigo(
    sesion: State<'_, ServiciosSesion>,
    nombre_usuario: String,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "nombre_usuario": nombre_usuario.trim() });
    logica::con_sesion(
        &sesion,
        logica::peticion(MetodoHttp::Post, logica::RUTA_AMISTADES, Some(cuerpo)),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn responder_amistad(
    sesion: State<'_, ServiciosSesion>,
    amistad_id: String,
    aceptar: bool,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "aceptar": aceptar });
    logica::con_sesion(
        &sesion,
        logica::peticion(
            MetodoHttp::Post,
            logica::ruta_respuesta_amistad(&amistad_id),
            Some(cuerpo),
        ),
    )
    .await
}

/// Amigos e invitaciones enviadas y recibidas.
#[tauri::command]
pub async fn listar_amistades(sesion: State<'_, ServiciosSesion>) -> Result<Value, ErrorSesionDto> {
    logica::con_sesion(
        &sesion,
        logica::peticion(MetodoHttp::Get, logica::RUTA_AMISTADES, None),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn eliminar_amistad(
    sesion: State<'_, ServiciosSesion>,
    amistad_id: String,
) -> Result<Value, ErrorSesionDto> {
    logica::con_sesion(
        &sesion,
        logica::peticion(MetodoHttp::Delete, logica::ruta_amistad(&amistad_id), None),
    )
    .await
}

// --- Grupos ----------------------------------------------------------------

/// Quien lo crea queda como administrador. `moneda` es la del grupo (por
/// ejemplo, "USD"); descripción y fecha de la actividad son opcionales.
#[tauri::command(rename_all = "snake_case")]
pub async fn crear_grupo(
    sesion: State<'_, ServiciosSesion>,
    nombre: String,
    moneda: String,
    descripcion: Option<String>,
    fecha_actividad: Option<String>,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = logica::cuerpo_crear_grupo(&nombre, &moneda, descripcion, fecha_actividad);
    logica::con_sesion(
        &sesion,
        logica::peticion(MetodoHttp::Post, logica::RUTA_GRUPOS, Some(cuerpo)),
    )
    .await
}

/// Grupos del usuario e invitaciones pendientes: `{ grupos, invitaciones }`.
#[tauri::command]
pub async fn listar_grupos(sesion: State<'_, ServiciosSesion>) -> Result<Value, ErrorSesionDto> {
    logica::con_sesion(
        &sesion,
        logica::peticion(MetodoHttp::Get, logica::RUTA_GRUPOS, None),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn invitar_a_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
    nombre_usuario: String,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "nombre_usuario": nombre_usuario.trim() });
    logica::con_sesion(
        &sesion,
        logica::peticion(
            MetodoHttp::Post,
            logica::ruta_miembros_grupo(&grupo_id),
            Some(cuerpo),
        ),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn responder_invitacion_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
    aceptar: bool,
) -> Result<Value, ErrorSesionDto> {
    let cuerpo = json!({ "aceptar": aceptar });
    logica::con_sesion(
        &sesion,
        logica::peticion(
            MetodoHttp::Post,
            logica::ruta_respuesta_invitacion_grupo(&grupo_id),
            Some(cuerpo),
        ),
    )
    .await
}

/// `{ grupo, miembros, gastos (con partes), balances }`.
#[tauri::command(rename_all = "snake_case")]
pub async fn ver_grupo(
    sesion: State<'_, ServiciosSesion>,
    grupo_id: String,
) -> Result<Value, ErrorSesionDto> {
    logica::con_sesion(
        &sesion,
        logica::peticion(MetodoHttp::Get, logica::ruta_grupo(&grupo_id), None),
    )
    .await
}

// --- Gastos de grupo y división -------------------------------------------

/// Vista previa local, en vivo, de cuánto le toca a cada uno. No necesita
/// sesión ni conexión.
#[tauri::command(rename_all = "snake_case")]
pub fn previsualizar_division(
    monto: String,
    regla: ReglaDto,
) -> Result<Vec<ParteDto>, ErrorSesionDto> {
    logica::previsualizar_division_en(monto, regla)
}
