//! Comandos Tauri de presupuestos y del avance presupuestario.
//!
//! La validación, los cálculos y el armado de cada DTO viven en `logica`,
//! para poder probarlos sin el runtime de Tauri.

mod logica;

pub use logica::{
    AvancePresupuestoDto, AvisoDto, GastoCategoriaDto, GastoPorCategoriaDto,
    InformeAvancePresupuestarioDto, PresupuestoDto, SubtotalGastoDto,
    TasaFaltantePresupuestariaDto,
};
pub(crate) use logica::{avisos_al_registrar, definir, gasto_en_rango, informe_del_mes};

use serde_json::Value;
use tauri::State;

use super::cuentas::ErrorCampoDto;
use crate::composicion::Servicios;

/// Consulta el avance mensual y el informe por categoría.
///
/// `cuenta_id` es opcional; si se omite, se incluyen todas las cuentas.
#[tauri::command(rename_all = "snake_case")]
pub fn consultar_avance_presupuestario(
    servicios: State<'_, Servicios>,
    mes: String,
    cuenta_id: Option<String>,
) -> Result<InformeAvancePresupuestarioDto, ErrorCampoDto> {
    logica::consultar_avance_presupuestario_en(&servicios, &mes, cuenta_id.as_deref())
}

/// `invoke('listar_presupuestos', { mes })` con mes "AAAA-MM".
#[tauri::command(rename_all = "snake_case")]
pub fn listar_presupuestos(
    servicios: State<'_, Servicios>,
    mes: String,
) -> Result<Vec<PresupuestoDto>, ErrorCampoDto> {
    logica::listar(&servicios, &mes)
}

/// `invoke('gasto_por_categoria', { desde, hasta, cuenta_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn gasto_por_categoria(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
) -> Result<Vec<GastoCategoriaDto>, ErrorCampoDto> {
    gasto_en_rango(&servicios, &desde, &hasta, cuenta_id.as_deref())
}

/// `invoke('definir_presupuesto', { categoria_id, limite, umbral })`. El
/// límite va en la moneda base y rige desde el mes actual; los meses
/// anteriores conservan el suyo.
#[tauri::command(rename_all = "snake_case")]
pub fn definir_presupuesto(
    servicios: State<'_, Servicios>,
    categoria_id: String,
    limite: String,
    umbral: Option<Value>,
) -> Result<(), ErrorCampoDto> {
    definir(&servicios, categoria_id, limite, umbral)
}

/// `invoke('quitar_presupuesto', { categoria_id })`. Desde el mes actual.
#[tauri::command(rename_all = "snake_case")]
pub fn quitar_presupuesto(
    servicios: State<'_, Servicios>,
    categoria_id: String,
) -> Result<(), ErrorCampoDto> {
    logica::quitar(&servicios, &categoria_id)
}
