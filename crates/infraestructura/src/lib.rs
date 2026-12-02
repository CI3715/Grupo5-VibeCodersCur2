//! Adaptadores concretos (hoy: SQLite) sobre los puertos del crate
//! `aplicacion` y los tipos del crate `dominio`.

pub mod cuentas;
pub mod generador_ids_uuid;
pub mod identificador_dispositivo;
pub mod reloj_sistema;
pub mod sqlite_eventos;
pub mod sync_libro;
pub mod transporte_carpeta;
pub mod transporte_git;

pub use generador_ids_uuid::GeneradorIdsUuid;
pub use reloj_sistema::RelojSistema;
pub use transporte_carpeta::TransporteCarpeta;

#[cfg(test)]
mod contratos_almacen;
#[cfg(test)]
mod entrega9_eventos_nuevos;
