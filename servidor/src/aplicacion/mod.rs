//! Capa de aplicación del servidor.
//!
//! Esta capa conoce el dominio, pero no conoce Postgres,
//! Argon2, JWT ni Axum.

pub mod casos_uso;
pub mod puertos;

// Los fakes solo existen para las pruebas automatizadas.
#[cfg(test)]
pub(crate) mod fakes;

// Repositorios sociales en memoria para probar Entrega 6
// sin depender de Postgres.
#[cfg(test)]
pub(crate) mod fakes_sociales;
