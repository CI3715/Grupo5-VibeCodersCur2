//! Comandos Tauri de cuentas: `listar_monedas`, `listar_cuentas` y `crear_cuenta`.
//!
//! Cada comando solo toma las piezas ya armadas en la raíz de composición
//! (`crate::composicion`) y llama al caso de uso del crate `aplicacion`. La
//! validación y el armado de cada DTO viven en `logica`, para poder
//! probarlos sin el runtime de Tauri.

mod logica;

pub use logica::{CuentaDto, ErrorCampoDto, ListadoCuentasDto, MonedaDto, SubtotalDto};
pub(crate) use logica::{crear, listar, listar_monedas_en};

use aplicacion::casos_uso::SolicitudCrearCuenta;
use tauri::State;

use crate::composicion::Servicios;

#[tauri::command]
pub fn listar_monedas(servicios: State<'_, Servicios>) -> Result<Vec<MonedaDto>, ErrorCampoDto> {
    listar_monedas_en(&servicios)
}

#[tauri::command]
pub fn listar_cuentas(servicios: State<'_, Servicios>) -> Result<ListadoCuentasDto, ErrorCampoDto> {
    listar(&servicios)
}

/// La interfaz envía los campos sueltos: `invoke('crear_cuenta', { nombre, tipo,
/// moneda, saldo_inicial })`. `rename_all` hace que `saldo_inicial` se reciba
/// tal cual (por defecto Tauri esperaría `saldoInicial`).
#[tauri::command(rename_all = "snake_case")]
pub fn crear_cuenta(
    servicios: State<'_, Servicios>,
    nombre: String,
    tipo: String,
    moneda: String,
    saldo_inicial: String,
) -> Result<CuentaDto, ErrorCampoDto> {
    crear(
        &servicios,
        SolicitudCrearCuenta {
            nombre,
            tipo,
            moneda,
            saldo_inicial,
        },
    )
}
