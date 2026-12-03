//! Sugerencia local de categoria para un gasto nuevo (RF-INF-06, ADR 0004).
//!
//! ```
//! use sugerencia::{CategoriaActiva, GastoHistorial, IndiceSugerencias};
//!
//! let categorias = [
//!     CategoriaActiva { id: "cat-alimentacion".into(), nombre: "Alimentación".into(), padre_id: None },
//!     CategoriaActiva { id: "sub-mercado".into(), nombre: "Mercado".into(), padre_id: Some("cat-alimentacion".into()) },
//! ];
//! let mut indice = IndiceSugerencias::construir([GastoHistorial {
//!     nota: "Mercado del sábado".into(),
//!     categoria_id: "sub-mercado".into(),
//! }]);
//!
//! let sugerencia = indice.sugerir("mercado", &categorias).unwrap();
//! assert_eq!(sugerencia.ruta, "Alimentación > Mercado");
//! assert_eq!(sugerencia.motivo, "la usaste en 'Mercado del sábado'");
//!
//! // Lo que el usuario confirma alimenta el historial
//! indice.agregar(GastoHistorial { nota: "Panadería".into(), categoria_id: "cat-alimentacion".into() });
//! assert_eq!(indice.sugerir("panaderia", &categorias).unwrap().ruta, "Alimentación");
//! ```

#![forbid(unsafe_code)]

mod diccionario;
mod indice;
mod normalizar;
mod tipos;

pub use indice::IndiceSugerencias;
pub use normalizar::{normalizar, palabras_significativas};
pub use tipos::{CategoriaActiva, GastoHistorial, Sugerencia};
