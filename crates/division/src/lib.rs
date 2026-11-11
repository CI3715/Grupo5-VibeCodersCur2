//! Division exacta de gastos de grupo y balances.
//! Compartido por el servidor y la app.
//!
//! ```
//! use division::{Participante, Regla, TipoRegla, dividir};
//! use rust_decimal::Decimal;
//!
//! let regla = Regla {
//!     tipo: TipoRegla::Iguales,
//!     participantes: ["ana", "beto", "carla"]
//!         .map(|usuario| Participante { usuario: usuario.into(), valor: None })
//!         .into(),
//! };
//! let partes = dividir(Decimal::new(10000, 2), &regla).unwrap();
//!
//! assert_eq!(partes[0].monto.to_string(), "33.34");
//! assert!(partes[0].con_residuo);
//! ```

mod balance;
mod dividir;
mod error;

pub use balance::{Balance, GastoDividido, calcular_balances};
pub use dividir::{Parte, Participante, Regla, TipoRegla, dividir};
pub use error::ErrorDivision;
