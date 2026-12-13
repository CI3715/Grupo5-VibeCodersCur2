//! Comandos Tauri de categorías de la Entrega 9: `renombrar_categoria`,
//! `archivar_categoria`, `eliminar_categoria`, `elegir_categoria_grupo` y
//! `sugerir_categoria`. `listar_categorias` y `crear_categoria` siguen en
//! `movimientos.rs`.
//!
//! La validación y las llamadas a los casos de uso viven en `logica`, para
//! poder probarlas sin el runtime de Tauri.

mod logica;

pub use logica::{ErrorCategoriaDto, SugerenciaDto};

use tauri::{AppHandle, Manager, Runtime, State};

use crate::composicion::Servicios;

/// `invoke('renombrar_categoria', { id, nombre })`.
#[tauri::command(rename_all = "snake_case")]
pub fn renombrar_categoria(
    servicios: State<'_, Servicios>,
    id: String,
    nombre: String,
) -> Result<(), ErrorCategoriaDto> {
    logica::renombrar(&servicios, &id, &nombre)
}

/// `invoke('archivar_categoria', { id })`. También archiva sus subcategorías.
#[tauri::command(rename_all = "snake_case")]
pub fn archivar_categoria(
    servicios: State<'_, Servicios>,
    id: String,
) -> Result<(), ErrorCategoriaDto> {
    logica::archivar(&servicios, &id)
}

/// `invoke('eliminar_categoria', { id })`. Solo si nunca tuvo movimientos,
/// presupuesto ni subcategorías; si no, el error trae `ofrecer_archivar`.
#[tauri::command(rename_all = "snake_case")]
pub fn eliminar_categoria(
    servicios: State<'_, Servicios>,
    id: String,
) -> Result<(), ErrorCategoriaDto> {
    logica::eliminar(&servicios, &id)
}

/// `invoke('elegir_categoria_grupo', { grupo_id, categoria_id })`. Con
/// `categoria_id` vacío o `null` el grupo vuelve a "Otros gastos". Es una
/// preferencia local: no es un evento del libro.
#[tauri::command(rename_all = "snake_case")]
pub fn elegir_categoria_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
    categoria_id: Option<String>,
) -> Result<(), ErrorCategoriaDto> {
    logica::elegir_para_grupo(&servicios, &grupo_id, categoria_id.as_deref())
}

/// `invoke('obtener_categoria_grupo', { grupo_id })`: la categoría guardada
/// para el grupo, o `null` si usa "Otros gastos".
#[tauri::command(rename_all = "snake_case")]
pub fn obtener_categoria_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
) -> Result<Option<String>, ErrorCategoriaDto> {
    logica::obtener_categoria_grupo_en(&servicios, &grupo_id)
}

/// `invoke('sugerir_categoria', { texto })`. La interfaz la llama con
/// debounce; con el índice armado tarda microsegundos más la lectura de las
/// categorías activas.
#[tauri::command(rename_all = "snake_case")]
pub fn sugerir_categoria(
    servicios: State<'_, Servicios>,
    texto: String,
) -> Result<Option<SugerenciaDto>, ErrorCategoriaDto> {
    logica::sugerir(&servicios, &texto)
}

/// Arma el índice de la sugerencia sin bloquear el arranque.
pub fn preparar_sugerencias<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let servicios = app.state::<Servicios>();
        // Sin detalle: el error de SQLite no trae notas, pero no hace falta.
        if logica::sugerir(&servicios, "").is_err() {
            log::warn!("No se pudo preparar la sugerencia de categoría.");
        }
    });
}
