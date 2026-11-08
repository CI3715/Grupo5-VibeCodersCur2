//! Implementaciones reales (Postgres, Argon2) de los puertos definidos en
//! `aplicacion::puertos`. Ni el dominio ni la aplicación conocen nada de
//! este módulo ni de `sqlx` — ver docs/adr/0002-base-de-datos-del-servidor.md.

mod hasher_argon2;
mod repositorio_usuarios_postgres;

pub use hasher_argon2::HasherArgon2;
pub use repositorio_usuarios_postgres::RepositorioUsuariosPostgres;
