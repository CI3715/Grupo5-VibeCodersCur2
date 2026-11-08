//! Implementación real de `AlmacenSesion`: guarda la sesión en el almacén de
//! secretos del sistema operativo con `keyring` (Credential Manager en
//! Windows, Keychain en macOS, Secret Service en Linux).

use aplicacion::puertos::{AlmacenSesion, SesionGuardada, UsuarioSocial};
use serde::{Deserialize, Serialize};

const SERVICIO: &str = "com.vibecoders.cuentasclaras";
const CUENTA: &str = "sesion";

/// Error del almacén de secretos. Nunca incluye el contenido guardado: así el
/// token no puede terminar en un log aunque se imprima el error.
#[derive(Debug)]
pub enum ErrorAlmacenKeyring {
    /// El sistema no tiene un almacén de secretos disponible (por ejemplo,
    /// Linux o WSL sin gnome-keyring).
    NoDisponible,
    /// Descripción para el log (se muestra con `{:?}`).
    Fallo(#[allow(dead_code)] String),
}

impl From<keyring::Error> for ErrorAlmacenKeyring {
    fn from(error: keyring::Error) -> Self {
        match error {
            keyring::Error::NoDefaultStore | keyring::Error::NoStorageAccess(_) => {
                Self::NoDisponible
            }
            // Estas variantes llevan los bytes guardados: no se copian.
            keyring::Error::BadEncoding(_) | keyring::Error::BadDataFormat(..) => {
                Self::Fallo("la sesión guardada no se puede leer".to_string())
            }
            otro => Self::Fallo(otro.to_string()),
        }
    }
}

/// Lo que se guarda, en JSON, como "contraseña" de la entrada del keyring.
#[derive(Serialize, Deserialize)]
struct SesionJson {
    token: String,
    vence_en: String,
    usuario: UsuarioJson,
}

#[derive(Serialize, Deserialize)]
struct UsuarioJson {
    id: String,
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    fecha_alta: String,
}

pub struct AlmacenSesionKeyring {
    servicio: String,
    cuenta: String,
}

impl AlmacenSesionKeyring {
    pub fn nuevo() -> Self {
        Self::con_nombre(SERVICIO, CUENTA)
    }

    /// Permite usar otra entrada (por ejemplo, en pruebas manuales).
    pub fn con_nombre(servicio: &str, cuenta: &str) -> Self {
        Self {
            servicio: servicio.to_string(),
            cuenta: cuenta.to_string(),
        }
    }

    fn entrada(&self) -> Result<keyring::Entry, ErrorAlmacenKeyring> {
        Ok(keyring::Entry::new(&self.servicio, &self.cuenta)?)
    }
}

impl AlmacenSesion for AlmacenSesionKeyring {
    type Error = ErrorAlmacenKeyring;

    fn guardar(&self, sesion: &SesionGuardada) -> Result<(), Self::Error> {
        let json = serde_json::to_string(&SesionJson {
            token: sesion.token.clone(),
            vence_en: sesion.vence_en.clone(),
            usuario: UsuarioJson {
                id: sesion.usuario.id.clone(),
                nombre_usuario: sesion.usuario.nombre_usuario.clone(),
                nombre_visible: sesion.usuario.nombre_visible.clone(),
                correo: sesion.usuario.correo.clone(),
                fecha_alta: sesion.usuario.fecha_alta.clone(),
            },
        })
        .map_err(|_| ErrorAlmacenKeyring::Fallo("no se pudo preparar la sesión".to_string()))?;

        Ok(self.entrada()?.set_password(&json)?)
    }

    fn leer(&self) -> Result<Option<SesionGuardada>, Self::Error> {
        let texto = match self.entrada()?.get_password() {
            Ok(texto) => texto,
            Err(keyring::Error::NoEntry) => return Ok(None),
            Err(error) => return Err(error.into()),
        };

        // Una entrada con otro formato (de una versión anterior, o dañada) no
        // sirve como sesión: se descarta y el usuario vuelve a iniciar sesión.
        let Ok(sesion) = serde_json::from_str::<SesionJson>(&texto) else {
            log::warn!("Sesión guardada con formato inválido; se descarta.");
            self.borrar()?;
            return Ok(None);
        };

        Ok(Some(SesionGuardada {
            token: sesion.token,
            vence_en: sesion.vence_en,
            usuario: UsuarioSocial {
                id: sesion.usuario.id,
                nombre_usuario: sesion.usuario.nombre_usuario,
                nombre_visible: sesion.usuario.nombre_visible,
                correo: sesion.usuario.correo,
                fecha_alta: sesion.usuario.fecha_alta,
            },
        }))
    }

    fn borrar(&self) -> Result<(), Self::Error> {
        match self.entrada()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_error_no_copia_los_bytes_guardados() {
        let error =
            ErrorAlmacenKeyring::from(keyring::Error::BadEncoding(b"token-secreto".to_vec()));

        assert!(!format!("{error:?}").contains("token-secreto"));
    }

    /// Usa el almacén de secretos real del sistema, así que no corre por
    /// defecto: `cargo test -p cliente_cuentas_claras -- --ignored keyring`.
    #[test]
    #[ignore]
    fn guarda_lee_y_borra_en_el_keyring_real() {
        let almacen = AlmacenSesionKeyring::con_nombre(SERVICIO, "prueba-automatica");
        let sesion = SesionGuardada {
            token: "token-de-prueba".to_string(),
            vence_en: "2026-11-08T12:00:00Z".to_string(),
            usuario: UsuarioSocial {
                id: "1".to_string(),
                nombre_usuario: "angel".to_string(),
                nombre_visible: "Angel".to_string(),
                correo: "angel@ejemplo.com".to_string(),
                fecha_alta: "2026-11-08T12:00:00Z".to_string(),
            },
        };

        almacen.guardar(&sesion).unwrap();
        assert_eq!(almacen.leer().unwrap(), Some(sesion));
        almacen.borrar().unwrap();
        assert_eq!(almacen.leer().unwrap(), None);
        almacen.borrar().unwrap();
    }
}
