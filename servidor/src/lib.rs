//! Biblioteca del servidor de Cuentas Claras.
//!
//! Exponer las capas desde una librería permite que las pruebas
//! HTTP y los adaptadores reales utilicen los mismos contratos
//! sin depender directamente del binario `main.rs`.

pub mod aplicacion;
pub mod configuracion;
pub mod dominio;
pub mod infraestructura;
pub mod routes;
