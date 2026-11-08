//! Implementaciones reales (Postgres) de los puertos definidos en
//! `aplicacion::puertos`. Ni el dominio ni la aplicación conocen nada de
//! este módulo ni de `sqlx` — ver docs/adr/0002-base-de-datos-del-servidor.md.

mod repositorio_usuarios_postgres;

pub use repositorio_usuarios_postgres::RepositorioUsuariosPostgres;
