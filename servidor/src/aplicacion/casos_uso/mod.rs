//! Casos de uso del servidor.
//!
//! Coordinan dominio y puertos sin conocer Axum,
//! Postgres, Argon2 ni JWT.

mod iniciar_sesion;
mod obtener_perfil;
mod registrar_usuario;

pub use registrar_usuario::{
    ErrorRegistrarUsuario, RegistrarUsuario, SolicitudRegistrarUsuario, UsuarioRegistrado,
};

pub use iniciar_sesion::{
    ErrorIniciarSesion, IniciarSesion, SesionIniciada, SolicitudIniciarSesion,
};

pub use obtener_perfil::{ErrorObtenerPerfil, ObtenerPerfil, PerfilUsuario};
