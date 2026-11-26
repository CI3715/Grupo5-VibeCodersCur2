//! Implementaciones reales de los puertos de sesión que solo usa la app:
//! el cliente HTTP hacia el servidor y el almacén de secretos del sistema.
//! Viven aquí y no en `infraestructura` porque el servidor también depende de
//! ese crate y no necesita ni HTTP de cliente ni keyring.

mod almacen_sesion_keyring;
mod cliente_social_http;
mod secretos_sincronizacion;

pub use almacen_sesion_keyring::{AlmacenSesionKeyring, ErrorAlmacenKeyring};
pub use cliente_social_http::ClienteSocialHttp;
#[cfg(test)]
pub use secretos_sincronizacion::SecretosEnMemoria;
pub use secretos_sincronizacion::{SecretosSincronizacion, SecretosSincronizacionKeyring};
