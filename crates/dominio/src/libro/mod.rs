//! Contexto Libro: cuentas, categorías, movimientos y sus eventos.

mod categoria;
mod cuenta;
mod error;
mod eventos;
mod movimiento;
mod saldo;
mod tipo_cuenta;
mod tipo_movimiento;

pub use categoria::{Categoria, IdCategoria};
pub use cuenta::{Cuenta, IdCuenta, buscar_moneda};
pub use error::{ErrorCategoria, ErrorCuenta, ErrorMovimiento};
pub use eventos::{CategoriaCreada, CuentaCreada, MovimientoCorregido, MovimientoRegistrado};
pub use movimiento::{IdMovimiento, Movimiento};
pub use saldo::{ComposicionSaldo, calcular_saldo};
pub use tipo_cuenta::TipoCuenta;
pub use tipo_movimiento::TipoMovimiento;
