//! Comandos de la Entrega 10: los tres informes y la versión de la app.
//!
//! La validación y el armado de cada informe viven en `logica`, para poder
//! probarlos sin el runtime de Tauri.

mod logica;

pub use logica::{
    ComposicionDto, ComposicionMonedaDto, FaltanteDto, GastoCategoriaInformeDto,
    InformePatrimonioDto, MesEvolucionDto, MesPatrimonioDto,
};

use serde::Serialize;
use tauri::State;

use super::cuentas::ErrorCampoDto;
use crate::composicion::Servicios;

#[derive(Debug, Serialize, PartialEq)]
pub struct VersionAppDto {
    /// La de tauri.conf.json, la misma que lleva el instalador.
    pub version: String,
    /// "windows" | "linux" | "android" | "macos".
    pub plataforma: String,
    /// A qué servidor habla esta compilación. No está en el contrato; lo usa
    /// la pantalla "Acerca de".
    pub servidor: String,
}

/// `invoke('informe_patrimonio', { desde, hasta, cuenta_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn informe_patrimonio(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
) -> Result<InformePatrimonioDto, ErrorCampoDto> {
    logica::informe_patrimonio_en(&servicios, &desde, &hasta, cuenta_id.as_deref())
}

/// `invoke('informe_gasto_categoria', { desde, hasta, cuenta_id?, categoria_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn informe_gasto_categoria(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
    categoria_id: Option<String>,
) -> Result<Vec<GastoCategoriaInformeDto>, ErrorCampoDto> {
    logica::informe_gasto_categoria_en(
        &servicios,
        &desde,
        &hasta,
        cuenta_id.as_deref(),
        categoria_id.as_deref(),
    )
}

/// `invoke('informe_evolucion_mensual', { desde, hasta, cuenta_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn informe_evolucion_mensual(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
) -> Result<Vec<MesEvolucionDto>, ErrorCampoDto> {
    logica::informe_evolucion_mensual_en(&servicios, &desde, &hasta, cuenta_id.as_deref())
}

/// `invoke('version_app')`.
#[tauri::command]
pub fn version_app(app: tauri::AppHandle) -> VersionAppDto {
    VersionAppDto {
        version: app.package_info().version.to_string(),
        plataforma: std::env::consts::OS.to_string(),
        servidor: crate::servidor_url::url_servidor(),
    }
}
