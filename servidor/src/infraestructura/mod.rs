//! Implementaciones reales (Postgres, Argon2, JWT) de los puertos definidos en
//! `aplicacion::puertos`. Ni el dominio ni la aplicación conocen nada de
//! este módulo ni de `sqlx` — ver docs/adr/0002-base-de-datos-del-servidor.md.

mod emisor_tokens_jwt;
mod hasher_argon2;
mod repositorio_usuarios_postgres;

pub use emisor_tokens_jwt::{EmisorTokensJwt, ErrorConfiguracionJwt};
pub use hasher_argon2::HasherArgon2;
pub use repositorio_usuarios_postgres::RepositorioUsuariosPostgres;
