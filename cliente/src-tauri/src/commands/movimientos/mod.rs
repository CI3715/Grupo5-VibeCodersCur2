//! Comandos Tauri de la Entrega 3: `listar_categorias`, `crear_categoria`,
//! `registrar_movimiento`, `corregir_movimiento` y `detalle_cuenta`.
//!
//! La validación y las llamadas a los casos de uso viven en `logica`, para
//! poder probarlas sin el runtime de Tauri.

mod logica;

pub use logica::{
    AjusteDto, CategoriaDto, DetalleCuentaDto, MovimientoDetalleDto, MovimientoDto,
    PrevisualizacionCorreccionDto, PrevisualizacionMovimientoDto,
};
pub(crate) use logica::{crear, detalle, listar, previsualizar, registrar};

use aplicacion::casos_uso::{SolicitudCorregirMovimiento, SolicitudCrearCategoria};
use tauri::State;

use super::cuentas::ErrorCampoDto;
use crate::composicion::Servicios;

/// `invoke('listar_categorias', { incluir_archivadas? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn listar_categorias(
    servicios: State<'_, Servicios>,
    incluir_archivadas: Option<bool>,
) -> Result<Vec<CategoriaDto>, ErrorCampoDto> {
    listar(&servicios, incluir_archivadas.unwrap_or(false))
}

/// `invoke('crear_categoria', { nombre, tipo?, padre_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn crear_categoria(
    servicios: State<'_, Servicios>,
    nombre: String,
    tipo: Option<String>,
    padre_id: Option<String>,
) -> Result<CategoriaDto, ErrorCampoDto> {
    crear(
        &servicios,
        SolicitudCrearCategoria {
            nombre,
            tipo: tipo.unwrap_or_default(),
            padre_id,
        },
    )
}

/// `invoke('registrar_movimiento', { cuenta_id, tipo, categoria_id, monto, fecha, nota })`.
/// La moneda no viaja: el caso de uso la toma de la cuenta.
#[tauri::command(rename_all = "snake_case")]
pub fn registrar_movimiento(
    servicios: State<'_, Servicios>,
    cuenta_id: String,
    tipo: String,
    categoria_id: String,
    monto: String,
    fecha: String,
    nota: Option<String>,
) -> Result<MovimientoDto, ErrorCampoDto> {
    registrar(
        &servicios,
        aplicacion::casos_uso::SolicitudRegistrarMovimiento {
            cuenta_id,
            tipo,
            monto,
            fecha,
            categoria_id,
            nota,
        },
    )
}

/// `invoke('previsualizar_movimiento', { cuenta_id, tipo, monto })`. No
/// guarda nada; con un monto todavía inválido llega un error en "monto".
#[tauri::command(rename_all = "snake_case")]
pub fn previsualizar_movimiento(
    servicios: State<'_, Servicios>,
    cuenta_id: String,
    tipo: String,
    monto: String,
) -> Result<PrevisualizacionMovimientoDto, ErrorCampoDto> {
    logica::previsualizar_movimiento_en(&servicios, &cuenta_id, &tipo, &monto)
}

/// `invoke('previsualizar_correccion', { movimiento_id, monto_correcto })`.
/// No guarda nada; si el monto no es válido llega el mismo error que al
/// corregir.
#[tauri::command(rename_all = "snake_case")]
pub fn previsualizar_correccion(
    servicios: State<'_, Servicios>,
    movimiento_id: String,
    monto_correcto: String,
) -> Result<PrevisualizacionCorreccionDto, ErrorCampoDto> {
    previsualizar(
        &servicios,
        SolicitudCorregirMovimiento {
            movimiento_id,
            monto_correcto,
        },
    )
}

/// `invoke('corregir_movimiento', { movimiento_id, monto_correcto })`.
#[tauri::command(rename_all = "snake_case")]
pub fn corregir_movimiento(
    servicios: State<'_, Servicios>,
    movimiento_id: String,
    monto_correcto: String,
) -> Result<AjusteDto, ErrorCampoDto> {
    logica::corregir(
        &servicios,
        SolicitudCorregirMovimiento {
            movimiento_id,
            monto_correcto,
        },
    )
}

/// `invoke('detalle_cuenta', { cuenta_id })`.
#[tauri::command(rename_all = "snake_case")]
pub fn detalle_cuenta(
    servicios: State<'_, Servicios>,
    cuenta_id: String,
) -> Result<DetalleCuentaDto, ErrorCampoDto> {
    detalle(&servicios, &cuenta_id)
}
