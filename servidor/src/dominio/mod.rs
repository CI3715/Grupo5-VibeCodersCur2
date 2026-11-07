//! Dominio propio del servidor de Cuentas Claras.
//!
//! Esta capa contiene las reglas de negocio relacionadas
//! con usuarios y autenticación.
//!
//! No conoce Axum, Postgres, Argon2, JWT ni ninguna
//! implementación de infraestructura.

mod usuario;

pub use usuario::{Contrasena, ErrorUsuario, Usuario, normalizar_correo};
