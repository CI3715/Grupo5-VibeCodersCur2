//! Adaptadores concretos (hoy: SQLite) sobre los puertos del crate
//! `aplicacion` y los tipos del crate `dominio`.
#![allow(dead_code)] // Aún no implementa el trait de repositorio de `aplicacion`; nada lo usa todavía fuera de los tests.

pub mod cuentas;
pub mod sqlite_eventos;
