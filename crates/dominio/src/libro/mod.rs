//! Contexto Libro: cuentas y sus eventos.

mod cuenta;
mod error;
mod eventos;
mod tipo_cuenta;

pub use cuenta::{Cuenta, IdCuenta, buscar_moneda};
pub use error::ErrorCuenta;
pub use eventos::CuentaCreada;
pub use tipo_cuenta::TipoCuenta;
