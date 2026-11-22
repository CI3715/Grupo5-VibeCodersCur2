//! Casos de uso del servidor.
//!
//! Coordinan dominio y puertos sin conocer Axum,
//! Postgres, Argon2 ni JWT.

mod amistades;
mod autorizacion_grupo;
mod crear_grupo;
mod iniciar_sesion;
mod invitar_a_grupo;
mod listar_grupos;
mod obtener_cambios;
mod obtener_perfil;
mod registrar_gasto_grupo;
mod registrar_usuario;
mod responder_invitacion_grupo;
mod ver_grupo;

pub use registrar_usuario::{
    ErrorRegistrarUsuario, RegistrarUsuario, SolicitudRegistrarUsuario, UsuarioRegistrado,
};

pub use amistades::{
    BuscarUsuario, EliminarAmistad, ErrorBuscarUsuario, ErrorEliminarAmistad, ErrorInvitarAmistad,
    ErrorListarAmistades, ErrorResponderInvitacionAmistad, InvitacionAmistadCreada,
    InvitacionAmistadRespondida, InvitarAmistad, ListadoAmistades, ListarAmistades,
    RelacionAmistad, ResponderInvitacionAmistad, SolicitudResponderInvitacionAmistad,
    UsuarioEncontrado,
};

pub use iniciar_sesion::{
    ErrorIniciarSesion, IniciarSesion, SesionIniciada, SolicitudIniciarSesion,
};

pub use obtener_perfil::{ErrorObtenerPerfil, ObtenerPerfil, PerfilUsuario};

pub use crear_grupo::{CrearGrupo, ErrorCrearGrupo, GrupoCreado, SolicitudCrearGrupo};

pub use listar_grupos::{
    ErrorListarGrupos, GrupoListado, InvitacionGrupoListado, ListadoGrupos, ListarGrupos,
};

pub use invitar_a_grupo::{
    ErrorInvitarAGrupo, InvitacionGrupoCreada, InvitarAGrupo, SolicitudInvitarAGrupo,
};

pub use responder_invitacion_grupo::{
    ErrorResponderInvitacionGrupo, InvitacionGrupoRespondida, ResponderInvitacionGrupo,
    SolicitudResponderInvitacionGrupo,
};

pub use registrar_gasto_grupo::{
    ErrorRegistrarGastoGrupo, GastoGrupoRegistrado, ParteGastoRegistrada, RegistrarGastoGrupo,
    ResultadoRegistrarGastoGrupo, SolicitudParticipanteGasto, SolicitudRegistrarGastoGrupo,
    SolicitudReglaGasto,
};

pub use ver_grupo::{
    BalanceGrupoVisto, ErrorVerGrupo, GastoGrupoVisto, GrupoVisto, MiembroGrupoVisto,
    ParteGastoVista, VerGrupo,
};

pub use obtener_cambios::{ErrorObtenerCambios, ObtenerCambios, ResultadoObtenerCambios};
