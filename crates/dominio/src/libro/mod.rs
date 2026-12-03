//! Contexto Libro: cuentas, categorias, movimientos y sus eventos.

mod ajuste;
mod categoria;
pub mod cuenta;
mod error;
mod eventos;
mod fecha;
mod movimiento;
mod presupuesto;
mod saldo;
mod tipo_cuenta;
pub mod tipo_movimiento;

pub use ajuste::Ajuste;
pub use categoria::{Categoria, IdCategoria};
pub use cuenta::{Cuenta, IdCuenta, buscar_moneda};
pub use error::{ErrorCuenta, ErrorMovimiento};
pub use eventos::{
    CategoriaArchivada, CategoriaCreada, CategoriaEliminada, CategoriaRenombrada, CuentaCreada,
    GastoDeGrupoAplicado, MonedaBaseCambiada, MovimientoCorregido, MovimientoRegistrado,
    PresupuestoDefinido, PresupuestoQuitado, TasaEliminada, TasaRegistrada,
};
pub use fecha::Fecha;
pub use movimiento::{IdMovimiento, Movimiento};
pub use presupuesto::{
    AvisoPresupuesto, ErrorEstadoPresupuesto, EstadoPresupuesto, aviso_por_cruce_presupuestario,
    estado_presupuesto, monto_excedido_presupuesto, porcentaje_presupuesto,
};
pub use saldo::{ComposicionSaldo, calcular_saldo};
pub use tipo_cuenta::TipoCuenta;
pub use tipo_movimiento::TipoMovimiento;
