//! Dominio propio del servidor de Cuentas Claras.
//!
//! Esta capa contiene las reglas de negocio relacionadas
//! con usuarios y autenticación.
//!
//! No conoce Axum, Postgres, Argon2, JWT ni ninguna
//! implementación de infraestructura.

mod gasto_grupo;
mod grupo;
mod usuario;

pub use usuario::{Contrasena, ErrorUsuario, Usuario, normalizar_correo};

pub use gasto_grupo::{ErrorGastoGrupo, GastoGrupo, ParteGasto};

pub use grupo::{ErrorGrupo, EstadoMiembroGrupo, Grupo, MiembroGrupo};
