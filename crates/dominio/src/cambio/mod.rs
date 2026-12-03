//! Contexto Cambio: monedas y montos (más adelante, también las tasas).

pub mod moneda;
mod monto;
mod tasa;

pub use moneda::{ErrorMoneda, MAXIMO_DECIMALES, Moneda, MonedaCreada, catalogo_de_fabrica};
pub use monto::{ErrorMonto, Monto};
pub use tasa::{
    ConversionMoneda, ErrorConversion, ErrorTasa, IdTasa, Tasa, consolidar_en_moneda_base,
    seleccionar_tasa_vigente, valorar_monto_en_moneda_base,
};
