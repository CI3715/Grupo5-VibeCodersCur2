//! Frase de paso y credenciales de Git de la sincronización del libro
//! (Entrega 8), en el almacén de secretos del sistema operativo.
//!
//! Nunca se guardan en el libro, en la base SQLite, en el destino ni en la
//! exportación. Cada instancia usa un servicio propio del keyring, armado
//! con el nombre de su dispositivo: dos instancias en la misma máquina (por
//! ejemplo, para la demo) no se pisan la frase ni las credenciales.

use infraestructura::transporte_git::CredencialesGit;
use serde::{Deserialize, Serialize};

use super::almacen_sesion_keyring::{
    EntradaKeyring,
    ErrorAlmacenKeyring,
    ErrorKeyring,
};

const PREFIJO_SERVICIO: &str = "com.vibecoders.cuentasclaras.sincronizacion-libro";
const CUENTA_FRASE: &str = "frase";
const CUENTA_CREDENCIALES: &str = "credenciales-git";

/// Lo que la sincronización necesita guardar en secreto.
pub trait SecretosSincronizacion {
    fn guardar_frase(&self, frase: &str) -> Result<(), ErrorAlmacenKeyring>;
    fn leer_frase(&self) -> Result<Option<String>, ErrorAlmacenKeyring>;
    /// `None` borra las credenciales guardadas (por ejemplo, al pasar a una
    /// carpeta compartida o a un repositorio sin autenticación).
    fn guardar_credenciales_git(
        &self,
        credenciales: Option<&CredencialesGit>,
    ) -> Result<(), ErrorAlmacenKeyring>;
    fn leer_credenciales_git(&self) -> Result<Option<CredencialesGit>, ErrorAlmacenKeyring>;
}

#[derive(Serialize, Deserialize)]
struct CredencialesJson {
    usuario: String,
    token: String,
}

pub struct SecretosSincronizacionKeyring {
    servicio: String,
}

impl SecretosSincronizacionKeyring {
    /// Un servicio del keyring por dispositivo: dos instancias con distinto
    /// `CUENTAS_CLARAS_DISPOSITIVO` (o distinta carpeta de datos) no
    /// comparten secretos.
    pub fn para_dispositivo(dispositivo: &str) -> Self {
        Self {
            servicio: nombre_servicio(dispositivo),
        }
    }

    fn entrada(&self, cuenta: &str) -> Result<EntradaKeyring, ErrorAlmacenKeyring> {
        Ok(EntradaKeyring::new(&self.servicio, cuenta)?)
    }

    fn leer(&self, cuenta: &str) -> Result<Option<String>, ErrorAlmacenKeyring> {
        match self.entrada(cuenta)?.get_password() {
            Ok(texto) => Ok(Some(texto)),
            Err(ErrorKeyring::NoEntry) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn borrar(&self, cuenta: &str) -> Result<(), ErrorAlmacenKeyring> {
        match self.entrada(cuenta)?.delete_credential() {
            Ok(()) | Err(ErrorKeyring::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

impl SecretosSincronizacion for SecretosSincronizacionKeyring {
    fn guardar_frase(&self, frase: &str) -> Result<(), ErrorAlmacenKeyring> {
        Ok(self.entrada(CUENTA_FRASE)?.set_password(frase)?)
    }

    fn leer_frase(&self) -> Result<Option<String>, ErrorAlmacenKeyring> {
        self.leer(CUENTA_FRASE)
    }

    fn guardar_credenciales_git(
        &self,
        credenciales: Option<&CredencialesGit>,
    ) -> Result<(), ErrorAlmacenKeyring> {
        let Some(c) = credenciales else {
            return self.borrar(CUENTA_CREDENCIALES);
        };
        let json = serde_json::to_string(&CredencialesJson {
            usuario: c.usuario.clone(),
            token: c.token.clone(),
        })
        .map_err(|_| {
            ErrorAlmacenKeyring::Fallo("no se pudieron preparar las credenciales".into())
        })?;
        Ok(self.entrada(CUENTA_CREDENCIALES)?.set_password(&json)?)
    }

    fn leer_credenciales_git(&self) -> Result<Option<CredencialesGit>, ErrorAlmacenKeyring> {
        let Some(texto) = self.leer(CUENTA_CREDENCIALES)? else {
            return Ok(None);
        };
        // Una entrada dañada no sirve: es como no tener credenciales, y el
        // remoto lo dirá como "credenciales rechazadas".
        Ok(serde_json::from_str::<CredencialesJson>(&texto)
            .ok()
            .map(|c| CredencialesGit {
                usuario: c.usuario,
                token: c.token,
            }))
    }
}

fn nombre_servicio(dispositivo: &str) -> String {
    format!("{PREFIJO_SERVICIO}.{dispositivo}")
}

/// Versión en memoria para las pruebas de los comandos.
#[cfg(test)]
#[derive(Default)]
pub struct SecretosEnMemoria {
    frase: std::sync::Mutex<Option<String>>,
    credenciales: std::sync::Mutex<Option<CredencialesGit>>,
}

#[cfg(test)]
impl SecretosSincronizacion for SecretosEnMemoria {
    fn guardar_frase(&self, frase: &str) -> Result<(), ErrorAlmacenKeyring> {
        *self.frase.lock().unwrap() = Some(frase.to_string());
        Ok(())
    }

    fn leer_frase(&self) -> Result<Option<String>, ErrorAlmacenKeyring> {
        Ok(self.frase.lock().unwrap().clone())
    }

    fn guardar_credenciales_git(
        &self,
        credenciales: Option<&CredencialesGit>,
    ) -> Result<(), ErrorAlmacenKeyring> {
        *self.credenciales.lock().unwrap() = credenciales.cloned();
        Ok(())
    }

    fn leer_credenciales_git(&self) -> Result<Option<CredencialesGit>, ErrorAlmacenKeyring> {
        Ok(self.credenciales.lock().unwrap().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_dispositivo_tiene_su_propio_servicio() {
        assert_ne!(nombre_servicio("laptop"), nombre_servicio("telefono"));
        assert!(nombre_servicio("laptop").starts_with(PREFIJO_SERVICIO));
    }

    /// Usa el keyring real del sistema, así que no corre por defecto:
    /// `cargo test -p cliente_cuentas_claras -- --ignored secretos`.
    #[test]
    #[ignore]
    fn secretos_guarda_lee_y_borra_en_el_keyring_real() {
        let secretos = SecretosSincronizacionKeyring::para_dispositivo("prueba-automatica");
        let credenciales = CredencialesGit {
            usuario: "beto".into(),
            token: "token-de-prueba".into(),
        };

        secretos.guardar_frase("una frase bastante larga").unwrap();
        secretos
            .guardar_credenciales_git(Some(&credenciales))
            .unwrap();
        assert_eq!(
            secretos.leer_frase().unwrap().as_deref(),
            Some("una frase bastante larga")
        );
        assert_eq!(
            secretos.leer_credenciales_git().unwrap(),
            Some(credenciales)
        );

        secretos.guardar_credenciales_git(None).unwrap();
        assert_eq!(secretos.leer_credenciales_git().unwrap(), None);
        secretos.borrar(CUENTA_FRASE).unwrap();
    }
}
