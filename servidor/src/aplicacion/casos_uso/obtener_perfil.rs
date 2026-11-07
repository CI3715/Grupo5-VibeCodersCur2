use thiserror::Error;

use crate::aplicacion::puertos::{ErrorRepositorioUsuarios, RepositorioUsuarios};

/// Datos públicos del usuario autenticado.
///
/// Esta estructura es la que posteriormente podrá
/// devolverse desde GET /usuarios/yo.
///
/// Nunca contiene contraseña ni hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerfilUsuario {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

/// Errores posibles al consultar el perfil propio.
#[derive(Debug, Error)]
pub enum ErrorObtenerPerfil {
    /// El identificador provenía de un token, pero
    /// no existe un usuario asociado.
    #[error("No se encontró el usuario autenticado.")]
    UsuarioNoEncontrado,

    /// Error interno del repositorio.
    #[error("No se pudo obtener el perfil.")]
    Repositorio(ErrorRepositorioUsuarios),
}

impl ErrorObtenerPerfil {
    /// ObtenerPerfil no recibe campos editables
    /// enviados por el usuario.
    pub fn campo(&self) -> Option<&str> {
        None
    }
}

/// Caso de uso encargado de obtener los datos
/// públicos del usuario autenticado.
pub struct ObtenerPerfil<'a, R>
where
    R: RepositorioUsuarios + ?Sized,
{
    repositorio: &'a R,
}

impl<'a, R> ObtenerPerfil<'a, R>
where
    R: RepositorioUsuarios + ?Sized,
{
    pub fn nuevo(repositorio: &'a R) -> Self {
        Self { repositorio }
    }

    /// Busca al usuario por el identificador obtenido
    /// previamente desde el token de autenticación.
    pub async fn ejecutar(&self, usuario_id: &str) -> Result<PerfilUsuario, ErrorObtenerPerfil> {
        let usuario = self
            .repositorio
            .buscar_por_id(usuario_id)
            .await
            .map_err(ErrorObtenerPerfil::Repositorio)?;

        let usuario = usuario.ok_or(ErrorObtenerPerfil::UsuarioNoEncontrado)?;

        Ok(PerfilUsuario {
            id: usuario.id().to_string(),

            nombre_usuario: usuario.nombre_usuario().to_string(),

            nombre_visible: usuario.nombre_visible().to_string(),

            correo: usuario.correo().to_string(),

            fecha_alta: usuario.fecha_alta().to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::aplicacion::fakes::RepositorioUsuariosMemoria;

    use crate::aplicacion::puertos::RepositorioUsuarios;

    use crate::dominio::Usuario;

    /// Crea un usuario en el repositorio para
    /// las pruebas del caso de uso.
    async fn preparar_usuario(repositorio: &RepositorioUsuariosMemoria) {
        let usuario = Usuario::nuevo(
            "usuario-1".to_string(),
            "daniela".to_string(),
            "Daniela".to_string(),
            "daniela@ejemplo.com".to_string(),
            "hash-no-publico".to_string(),
            "2026-11-07T15:00:00Z".to_string(),
        )
        .unwrap();

        repositorio.guardar(&usuario).await.unwrap();
    }

    #[tokio::test]
    async fn obtiene_el_perfil_del_usuario() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        preparar_usuario(&repositorio).await;

        let caso = ObtenerPerfil::nuevo(&repositorio);

        let perfil = caso.ejecutar("usuario-1").await.unwrap();

        assert_eq!(perfil.id, "usuario-1");

        assert_eq!(perfil.nombre_usuario, "daniela");

        assert_eq!(perfil.nombre_visible, "Daniela");

        assert_eq!(perfil.correo, "daniela@ejemplo.com");

        assert_eq!(perfil.fecha_alta, "2026-11-07T15:00:00Z");
    }

    #[tokio::test]
    async fn perfil_no_expone_hash_ni_contrasena() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        preparar_usuario(&repositorio).await;

        let perfil = ObtenerPerfil::nuevo(&repositorio)
            .ejecutar("usuario-1")
            .await
            .unwrap();

        let salida = format!("{perfil:?}");

        assert!(!salida.contains("hash-no-publico"));

        assert!(!salida.contains("contrasena"));
    }

    #[tokio::test]
    async fn devuelve_error_si_el_usuario_no_existe() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let caso = ObtenerPerfil::nuevo(&repositorio);

        let error = caso.ejecutar("usuario-inexistente").await.unwrap_err();

        assert!(matches!(error, ErrorObtenerPerfil::UsuarioNoEncontrado));
    }
}
