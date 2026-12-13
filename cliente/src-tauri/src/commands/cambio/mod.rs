//! Comandos Tauri de la Entrega 4: monedas propias, tasas de cambio, moneda
//! base y patrimonio consolidado.
//!
//! Igual que en `cuentas.rs`, cada comando solo toma las piezas de la raíz de
//! composición y llama al caso de uso. Los valores (tasas, saldos, totales)
//! viajan como texto; los errores llegan como `{ campo, mensaje }`, con
//! `campo: "general"` cuando no corresponden a un campo del formulario.
//!
//! La validación y las llamadas a los casos de uso viven en `logica`, para
//! poder probarlas sin el runtime de Tauri.

mod logica;

pub use logica::{
    ConsolidadoDto, CuentaPatrimonioDto, FaltanteDto, HistorialParDto, PatrimonioDto,
    SubtotalPatrimonioDto, TasaDto, TasaRegistradaDto, TasaUsadaDto,
};

use aplicacion::casos_uso::{SolicitudCrearMoneda, SolicitudRegistrarTasa};
use tauri::State;

use super::cuentas::{ErrorCampoDto, MonedaDto};
use crate::composicion::Servicios;

#[tauri::command(rename_all = "snake_case")]
pub fn crear_moneda(
    servicios: State<'_, Servicios>,
    codigo: String,
    nombre: String,
    simbolo: String,
    decimales: u32,
) -> Result<MonedaDto, ErrorCampoDto> {
    logica::crear_moneda_en(
        &servicios,
        SolicitudCrearMoneda {
            codigo,
            nombre,
            simbolo,
            decimales,
        },
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn registrar_tasa(
    servicios: State<'_, Servicios>,
    origen: String,
    destino: String,
    valor: String,
    fecha: String,
    fuente: String,
) -> Result<TasaRegistradaDto, ErrorCampoDto> {
    logica::registrar_tasa_en(
        &servicios,
        SolicitudRegistrarTasa {
            origen,
            destino,
            valor,
            fecha,
            fuente,
        },
    )
}

/// La interfaz envía `invoke('eliminar_tasa', { tasa_id })`.
#[tauri::command(rename_all = "snake_case")]
pub fn eliminar_tasa(
    servicios: State<'_, Servicios>,
    tasa_id: String,
) -> Result<(), ErrorCampoDto> {
    logica::eliminar_tasa_en(&servicios, &tasa_id)
}

#[tauri::command]
pub fn listar_tasas(
    servicios: State<'_, Servicios>,
) -> Result<Vec<HistorialParDto>, ErrorCampoDto> {
    logica::listar_tasas_en(&servicios)
}

#[tauri::command]
pub fn obtener_moneda_base(servicios: State<'_, Servicios>) -> Result<String, ErrorCampoDto> {
    logica::obtener_moneda_base_en(&servicios)
}

#[tauri::command]
pub fn cambiar_moneda_base(
    servicios: State<'_, Servicios>,
    codigo: String,
) -> Result<String, ErrorCampoDto> {
    logica::cambiar_moneda_base_en(&servicios, &codigo)
}

/// `fecha` en formato "AAAA-MM-DD"; hoy o una fecha pasada.
#[tauri::command]
pub fn consultar_patrimonio(
    servicios: State<'_, Servicios>,
    fecha: String,
) -> Result<PatrimonioDto, ErrorCampoDto> {
    logica::consultar_patrimonio_en(&servicios, &fecha)
}
