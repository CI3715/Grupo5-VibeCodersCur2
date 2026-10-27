//! Adaptadores concretos (hoy: SQLite) sobre los puertos del crate
//! `aplicacion` y los tipos del crate `dominio`.
#![allow(dead_code)] // Aún no implementa el trait de repositorio de `aplicacion`; nada lo usa todavía fuera de los tests.

pub mod cuentas;
pub mod generador_ids_uuid;
pub mod identificador_dispositivo;
pub mod monedas;
pub mod movimientos;
pub mod reloj_sistema;
pub mod sqlite_eventos;
pub mod tasas;

pub use generador_ids_uuid::GeneradorIdsUuid;
pub use reloj_sistema::RelojSistema;

#[cfg(test)]
mod contratos_almacen;
