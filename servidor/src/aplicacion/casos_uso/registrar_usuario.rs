use std::fmt;

use thiserror::Error;

use crate::dominio::{Contrasena, ErrorUsuario, Usuario};

use crate::aplicacion::puertos::{
    ErrorHasher, ErrorRepositorioUsuarios, GeneradorIds, HasherContrasenas, Reloj,
    RepositorioUsuarios,
};

/// Datos recibidos desde POST /usuarios.
///
/// Debug se implementa manualmente para impedir que una
/// contraseña termine accidentalmente en los logs.
pub struct SolicitudRegistrarUsuario {
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub contrasena: String,
}

impl fmt::Debug for SolicitudRegistrarUsuario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SolicitudRegistrarUsuario")
            .field("nombre_usuario", &self.nombre_usuario)
            .field("nombre_visible", &self.nombre_visible)
            .field("correo", &self.correo)
            .field("contrasena", &"[OCULTA]")
            .finish()
    }
}

/// Información pública devuelta después de un
/// registro exitoso.
///
/// Nunca contiene contraseña ni hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsuarioRegistrado {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

impl From<&Usuario> for UsuarioRegistrado {
    fn from(usuario: &Usuario) -> Self {
        Self {
            id: usuario.id().to_string(),

            nombre_usuario: usuario.nombre_usuario().to_string(),

            nombre_visible: usuario.nombre_visible().to_string(),

            correo: usuario.correo().to_string(),

            fecha_alta: usuario.fecha_alta().to_string(),
        }
    }
}

/// Errores posibles durante el registro.
#[derive(Debug, Error)]
pub enum ErrorRegistrarUsuario {
    /// Alguna regla del dominio no se cumplió.
    #[error("{0}")]
    DatosInvalidos(ErrorUsuario),

    /// Conflicto por nombre de usuario.
    #[error("El nombre de usuario ya está registrado.")]
    NombreUsuarioDuplicado,

    /// Conflicto por correo.
    #[error("El correo ya está registrado.")]
    CorreoDuplicado,

    /// Error interno al proteger la contraseña.
    #[error("No se pudo completar el registro.")]
    Hasher(ErrorHasher),

    /// Error interno de persistencia.
    #[error("No se pudo completar el registro.")]
    Repositorio(ErrorRepositorioUsuarios),
}

impl ErrorRegistrarUsuario {
    /// Campo que debe marcar la interfaz cuando
    /// el error pertenece a datos introducidos.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::DatosInvalidos(error) => Some(error.campo()),

            Self::NombreUsuarioDuplicado => Some("nombre_usuario"),

            Self::CorreoDuplicado => Some("correo"),

            Self::Hasher(_) | Self::Repositorio(_) => None,
        }
    }
}

/// Caso de uso encargado de registrar una persona
/// en el servidor.
/// Caso de uso encargado de registrar una persona
/// en el servidor.
pub struct RegistrarUsuario<'a, R, H, Rel, G>
where
    R: RepositorioUsuarios + ?Sized,
    H: HasherContrasenas + ?Sized,
    Rel: Reloj + ?Sized,
    G: GeneradorIds + ?Sized,
{
    repositorio: &'a R,
    hasher: &'a H,
    reloj: &'a Rel,
    generador_ids: &'a G,
}

impl<'a, R, H, Rel, G> RegistrarUsuario<'a, R, H, Rel, G>
where
    R: RepositorioUsuarios + ?Sized,
    H: HasherContrasenas + ?Sized,
    Rel: Reloj + ?Sized,
    G: GeneradorIds + ?Sized,
{
    pub fn nuevo(repositorio: &'a R, hasher: &'a H, reloj: &'a Rel, generador_ids: &'a G) -> Self {
        Self {
            repositorio,
            hasher,
            reloj,
            generador_ids,
        }
    }

    /// Valida, comprueba unicidad, protege la contraseña
    /// y persiste el usuario.
    pub async fn ejecutar(
        &self,
        solicitud: SolicitudRegistrarUsuario,
    ) -> Result<UsuarioRegistrado, ErrorRegistrarUsuario> {
        // Primero validamos todos los campos públicos.
        //
        // El correo se devuelve ya normalizado
        // a minúsculas.
        let (nombre_usuario, nombre_visible, correo) = Usuario::validar_datos_registro(
            &solicitud.nombre_usuario,
            &solicitud.nombre_visible,
            &solicitud.correo,
        )
        .map_err(ErrorRegistrarUsuario::DatosInvalidos)?;

        // La contraseña se valida antes de tocar
        // repositorio o hasher.
        let contrasena = Contrasena::nueva(solicitud.contrasena)
            .map_err(ErrorRegistrarUsuario::DatosInvalidos)?;

        // La aplicación comprueba duplicados para
        // poder devolver errores claros al usuario.
        if self
            .repositorio
            .buscar_por_nombre_usuario(&nombre_usuario)
            .await
            .map_err(mapear_error_repositorio)?
            .is_some()
        {
            return Err(ErrorRegistrarUsuario::NombreUsuarioDuplicado);
        }

        // El correo ya está normalizado.
        if self
            .repositorio
            .buscar_por_correo(&correo)
            .await
            .map_err(mapear_error_repositorio)?
            .is_some()
        {
            return Err(ErrorRegistrarUsuario::CorreoDuplicado);
        }

        // A partir de este punto la contraseña en
        // texto plano solamente se entrega al hasher.
        let hash = self
            .hasher
            .hashear(contrasena.valor())
            .map_err(ErrorRegistrarUsuario::Hasher)?;

        let usuario = Usuario::nuevo(
            self.generador_ids.generar(),
            nombre_usuario,
            nombre_visible,
            correo,
            hash,
            self.reloj.ahora(),
        )
        .map_err(ErrorRegistrarUsuario::DatosInvalidos)?;

        // La base de datos también debe garantizar
        // unicidad. Esto cubre una posible carrera:
        // otro registro pudo ocurrir entre la consulta
        // anterior y este INSERT.
        self.repositorio
            .guardar(&usuario)
            .await
            .map_err(mapear_error_repositorio)?;

        Ok(UsuarioRegistrado::from(&usuario))
    }
}

/// Traduce los errores del repositorio al lenguaje
/// del caso de uso.
///
/// Los duplicados conservan el campo específico para
/// poder convertirse posteriormente en HTTP 409.
fn mapear_error_repositorio(error: ErrorRepositorioUsuarios) -> ErrorRegistrarUsuario {
    match error {
        ErrorRepositorioUsuarios::NombreUsuarioDuplicado => {
            ErrorRegistrarUsuario::NombreUsuarioDuplicado
        }

        ErrorRepositorioUsuarios::CorreoDuplicado => ErrorRegistrarUsuario::CorreoDuplicado,

        otro => ErrorRegistrarUsuario::Repositorio(otro),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::aplicacion::fakes::{
        GeneradorIdsFalso, HasherContrasenasFalso, RelojFalso, RepositorioUsuariosMemoria,
    };

    use crate::aplicacion::puertos::RepositorioUsuarios;

    fn solicitud_valida() -> SolicitudRegistrarUsuario {
        SolicitudRegistrarUsuario {
            nombre_usuario: "daniela_01".to_string(),

            nombre_visible: "Daniela".to_string(),

            correo: "Daniela@Ejemplo.COM".to_string(),

            contrasena: "supersecreta123".to_string(),
        }
    }

    #[tokio::test]
    async fn registra_usuario_valido() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec!["usuario-1".to_string()]);

        let caso = RegistrarUsuario::nuevo(&repositorio, &hasher, &reloj, &ids);

        let resultado = caso.ejecutar(solicitud_valida()).await.unwrap();

        assert_eq!(resultado.id, "usuario-1");

        assert_eq!(resultado.correo, "daniela@ejemplo.com");

        let usuarios = repositorio.usuarios();

        assert_eq!(usuarios.len(), 1);

        // Nunca guardamos la contraseña original.
        assert_ne!(usuarios[0].hash_contrasena(), "supersecreta123");
    }

    #[tokio::test]
    async fn rechaza_nombre_usuario_duplicado() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let existente = Usuario::nuevo(
            "u-existente".to_string(),
            "daniela_01".to_string(),
            "Daniela".to_string(),
            "otro@ejemplo.com".to_string(),
            "hash".to_string(),
            "2026-11-07T10:00:00Z".to_string(),
        )
        .unwrap();

        repositorio.guardar(&existente).await.unwrap();

        let hasher = HasherContrasenasFalso::nuevo();

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec![]);

        let caso = RegistrarUsuario::nuevo(&repositorio, &hasher, &reloj, &ids);

        let error = caso.ejecutar(solicitud_valida()).await.unwrap_err();

        assert!(matches!(
            error,
            ErrorRegistrarUsuario::NombreUsuarioDuplicado
        ));

        assert_eq!(error.campo(), Some("nombre_usuario"));
    }

    #[tokio::test]
    async fn rechaza_correo_duplicado_sin_importar_mayusculas() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let existente = Usuario::nuevo(
            "u-existente".to_string(),
            "otra_persona".to_string(),
            "Otra".to_string(),
            "daniela@ejemplo.com".to_string(),
            "hash".to_string(),
            "2026-11-07T10:00:00Z".to_string(),
        )
        .unwrap();

        repositorio.guardar(&existente).await.unwrap();

        let hasher = HasherContrasenasFalso::nuevo();

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec![]);

        let caso = RegistrarUsuario::nuevo(&repositorio, &hasher, &reloj, &ids);

        let error = caso.ejecutar(solicitud_valida()).await.unwrap_err();

        assert!(matches!(error, ErrorRegistrarUsuario::CorreoDuplicado));

        assert_eq!(error.campo(), Some("correo"));
    }

    #[tokio::test]
    async fn rechaza_contrasena_corta_antes_de_guardar() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec![]);

        let caso = RegistrarUsuario::nuevo(&repositorio, &hasher, &reloj, &ids);

        let mut solicitud = solicitud_valida();

        solicitud.contrasena = "123".to_string();

        let error = caso.ejecutar(solicitud).await.unwrap_err();

        assert_eq!(error.campo(), Some("contrasena"));

        assert!(repositorio.usuarios().is_empty());
    }

    #[test]
    fn debug_de_solicitud_no_muestra_la_contrasena() {
        let solicitud = solicitud_valida();

        let salida = format!("{solicitud:?}");

        assert!(!salida.contains("supersecreta123"));

        assert!(salida.contains("[OCULTA]"));
    }
}
