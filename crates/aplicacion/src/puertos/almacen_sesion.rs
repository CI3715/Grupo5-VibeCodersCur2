use std::fmt;

use super::UsuarioSocial;

/// Sesión recordada entre aperturas de la app: el token, cuándo vence y el
/// último perfil conocido (para mostrar el nombre aunque el servidor esté
/// apagado).
#[derive(Clone, PartialEq, Eq)]
pub struct SesionGuardada {
    pub token: String,
    pub vence_en: String,
    pub usuario: UsuarioSocial,
}

impl fmt::Debug for SesionGuardada {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SesionGuardada")
            .field("token", &"***")
            .field("vence_en", &self.vence_en)
            .field("usuario", &self.usuario)
            .finish()
    }
}

/// Puerto para guardar la sesión. La implementación real usa el almacén de
/// secretos del sistema operativo (keyring), nunca un archivo en texto plano.
pub trait AlmacenSesion {
    type Error: fmt::Debug;

    fn guardar(&self, sesion: &SesionGuardada) -> Result<(), Self::Error>;

    /// `None` si no hay sesión guardada.
    fn leer(&self) -> Result<Option<SesionGuardada>, Self::Error>;

    /// Borrar cuando no hay sesión no es un error.
    fn borrar(&self) -> Result<(), Self::Error>;
}
