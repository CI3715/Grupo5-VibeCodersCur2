//! Contexto Libro: cuentas, categorias, movimientos y sus eventos.

mod categoria;
mod cuenta;
mod error;
mod eventos;
mod fecha;
mod movimiento;
mod tipo_cuenta;
mod tipo_movimiento;

pub use categoria::{Categoria, IdCategoria};
pub use cuenta::{Cuenta, IdCuenta, buscar_moneda};
pub use error::{ErrorCuenta, ErrorMovimiento};
pub use eventos::{CategoriaCreada, CuentaCreada, MovimientoRegistrado};
pub use fecha::Fecha;
pub use movimiento::{IdMovimiento, Movimiento};
pub use tipo_cuenta::TipoCuenta;
pub use tipo_movimiento::TipoMovimiento;
