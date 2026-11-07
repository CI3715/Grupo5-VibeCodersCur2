use std::fmt;

use thiserror::Error;

use crate::aplicacion::puertos::{
    EmisorTokens, ErrorHasher, ErrorRepositorioUsuarios, ErrorToken, HasherContrasenas, Reloj,
    RepositorioUsuarios,
};

use crate::dominio::normalizar_correo;

/// Datos recibidos desde POST /sesiones.
///
/// Implementamos Debug manualmente para impedir
/// que la contraseña aparezca accidentalmente en logs.
pub struct SolicitudIniciarSesion {
    pub correo: String,
    pub contrasena: String,
}

impl fmt::Debug for SolicitudIniciarSesion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SolicitudIniciarSesion")
            .field("correo", &self.correo)
            .field("contrasena", &"[OCULTA]")
            .finish()
    }
}

/// Resultado de un inicio de sesión exitoso.
///
/// Coincide con el contrato HTTP:
///
/// { token, vence_en }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SesionIniciada {
    pub token: String,
    pub vence_en: String,
}

/// Errores posibles durante el inicio de sesión.
#[derive(Debug, Error)]
pub enum ErrorIniciarSesion {
    /// IMPORTANTE:
    /// Este mismo error se utiliza tanto cuando
    /// el correo no existe como cuando la contraseña
    /// no coincide.
    #[error("Correo o contraseña incorrectos.")]
    CredencialesIncorrectas,

    /// Error interno del repositorio.
    #[error("No se pudo iniciar sesión.")]
    Repositorio(ErrorRepositorioUsuarios),

    /// Error interno del hasher.
    #[error("No se pudo iniciar sesión.")]
    Hasher(ErrorHasher),

    /// Error interno al emitir el token.
    #[error("No se pudo iniciar sesión.")]
    Token(ErrorToken),
}

impl ErrorIniciarSesion {
    /// Los errores de credenciales no se asocian a un
    /// campo específico, para no revelar qué dato falló.
    pub fn campo(&self) -> Option<&str> {
        None
    }
}

/// Caso de uso encargado de autenticar al usuario
/// y emitir una clave de acceso temporal.
pub struct IniciarSesion<'a, R, H, T, Rel>
where
    R: RepositorioUsuarios + ?Sized,
    H: HasherContrasenas + ?Sized,
    T: EmisorTokens + ?Sized,
    Rel: Reloj + ?Sized,
{
    repositorio: &'a R,
    hasher: &'a H,
    tokens: &'a T,
    reloj: &'a Rel,
}

impl<'a, R, H, T, Rel> IniciarSesion<'a, R, H, T, Rel>
where
    R: RepositorioUsuarios + ?Sized,
    H: HasherContrasenas + ?Sized,
    T: EmisorTokens + ?Sized,
    Rel: Reloj + ?Sized,
{
    pub fn nuevo(repositorio: &'a R, hasher: &'a H, tokens: &'a T, reloj: &'a Rel) -> Self {
        Self {
            repositorio,
            hasher,
            tokens,
            reloj,
        }
    }

    /// Busca el usuario, verifica su contraseña
    /// y emite un token temporal.
    pub async fn ejecutar(
        &self,
        solicitud: SolicitudIniciarSesion,
    ) -> Result<SesionIniciada, ErrorIniciarSesion> {
        // Si el correo ni siquiera tiene formato válido,
        // durante el login lo tratamos igual que cualquier
        // otra credencial incorrecta.
        //
        // No devolvemos detalles que permitan inferir
        // información sobre usuarios registrados.
        let correo = normalizar_correo(&solicitud.correo)
            .map_err(|_| ErrorIniciarSesion::CredencialesIncorrectas)?;

        let usuario = self
            .repositorio
            .buscar_por_correo(&correo)
            .await
            .map_err(ErrorIniciarSesion::Repositorio)?;

        // La ausencia del usuario produce exactamente
        // el mismo error que una contraseña incorrecta.
        let Some(usuario) = usuario else {
            return Err(ErrorIniciarSesion::CredencialesIncorrectas);
        };

        let coincide = self
            .hasher
            .verificar(&solicitud.contrasena, usuario.hash_contrasena())
            .map_err(ErrorIniciarSesion::Hasher)?;

        if !coincide {
            return Err(ErrorIniciarSesion::CredencialesIncorrectas);
        }

        // Solo después de comprobar las credenciales
        // emitimos la clave de acceso temporal.
        let token = self
            .tokens
            .emitir(usuario.id(), &self.reloj.ahora())
            .map_err(ErrorIniciarSesion::Token)?;

        Ok(SesionIniciada {
            token: token.token,
            vence_en: token.vence_en,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::aplicacion::fakes::{
        EmisorTokensFalso, HasherContrasenasFalso, RelojFalso, RepositorioUsuariosMemoria,
    };

    use crate::aplicacion::puertos::{EmisorTokens, HasherContrasenas, RepositorioUsuarios};

    use crate::dominio::Usuario;

    /// Guarda un usuario preparado para las
    /// pruebas de inicio de sesión.
    async fn guardar_usuario(
        repositorio: &RepositorioUsuariosMemoria,
        hasher: &HasherContrasenasFalso,
    ) {
        let hash = hasher.hashear("supersecreta123").unwrap();

        let usuario = Usuario::nuevo(
            "usuario-1".to_string(),
            "daniela".to_string(),
            "Daniela".to_string(),
            "daniela@ejemplo.com".to_string(),
            hash,
            "2026-11-07T12:00:00Z".to_string(),
        )
        .unwrap();

        repositorio.guardar(&usuario).await.unwrap();
    }

    #[tokio::test]
    async fn inicia_sesion_con_credenciales_validas() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        guardar_usuario(&repositorio, &hasher).await;

        let tokens = EmisorTokensFalso::nuevo(60);

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let caso = IniciarSesion::nuevo(&repositorio, &hasher, &tokens, &reloj);

        let resultado = caso
            .ejecutar(SolicitudIniciarSesion {
                // También comprobamos que el correo
                // se compare sin mayúsculas.
                correo: "DANIELA@EJEMPLO.COM".to_string(),

                contrasena: "supersecreta123".to_string(),
            })
            .await
            .unwrap();

        assert!(resultado.token.starts_with("token-prueba-"));

        assert!(!resultado.vence_en.is_empty());

        // Confirmamos que el token realmente
        // identifica al usuario autenticado.
        let identidad = tokens
            .verificar(&resultado.token, "2026-11-07T15:30:00Z")
            .unwrap();

        assert_eq!(identidad.usuario_id, "usuario-1");
    }

    #[tokio::test]
    async fn contrasena_incorrecta_devuelve_error_generico() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        guardar_usuario(&repositorio, &hasher).await;

        let tokens = EmisorTokensFalso::nuevo(60);

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let caso = IniciarSesion::nuevo(&repositorio, &hasher, &tokens, &reloj);

        let error = caso
            .ejecutar(SolicitudIniciarSesion {
                correo: "daniela@ejemplo.com".to_string(),

                contrasena: "incorrecta".to_string(),
            })
            .await
            .unwrap_err();

        assert!(matches!(error, ErrorIniciarSesion::CredencialesIncorrectas));

        assert_eq!(error.to_string(), "Correo o contraseña incorrectos.");
    }

    #[tokio::test]
    async fn usuario_inexistente_devuelve_el_mismo_error() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        let tokens = EmisorTokensFalso::nuevo(60);

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let caso = IniciarSesion::nuevo(&repositorio, &hasher, &tokens, &reloj);

        let error = caso
            .ejecutar(SolicitudIniciarSesion {
                correo: "nadie@ejemplo.com".to_string(),

                contrasena: "cualquiercosa".to_string(),
            })
            .await
            .unwrap_err();

        assert_eq!(error.to_string(), "Correo o contraseña incorrectos.");
    }

    #[tokio::test]
    async fn correo_invalido_tambien_devuelve_error_generico() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        let tokens = EmisorTokensFalso::nuevo(60);

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let caso = IniciarSesion::nuevo(&repositorio, &hasher, &tokens, &reloj);

        let error = caso
            .ejecutar(SolicitudIniciarSesion {
                correo: "correo-invalido".to_string(),

                contrasena: "cualquiercosa".to_string(),
            })
            .await
            .unwrap_err();

        assert_eq!(error.to_string(), "Correo o contraseña incorrectos.");
    }

    #[tokio::test]
    async fn los_dos_fallos_de_credenciales_tienen_el_mismo_mensaje() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let hasher = HasherContrasenasFalso::nuevo();

        guardar_usuario(&repositorio, &hasher).await;

        let tokens = EmisorTokensFalso::nuevo(60);

        let reloj = RelojFalso::nuevo("2026-11-07T15:00:00Z");

        let caso = IniciarSesion::nuevo(&repositorio, &hasher, &tokens, &reloj);

        let error_contrasena = caso
            .ejecutar(SolicitudIniciarSesion {
                correo: "daniela@ejemplo.com".to_string(),

                contrasena: "incorrecta".to_string(),
            })
            .await
            .unwrap_err();

        let error_usuario = caso
            .ejecutar(SolicitudIniciarSesion {
                correo: "noexiste@ejemplo.com".to_string(),

                contrasena: "incorrecta".to_string(),
            })
            .await
            .unwrap_err();

        assert_eq!(error_contrasena.to_string(), error_usuario.to_string());

        assert_eq!(
            error_usuario.to_string(),
            "Correo o contraseña incorrectos."
        );
    }

    #[test]
    fn debug_de_solicitud_no_revela_la_contrasena() {
        let solicitud = SolicitudIniciarSesion {
            correo: "daniela@ejemplo.com".to_string(),

            contrasena: "supersecreta123".to_string(),
        };

        let salida = format!("{solicitud:?}");

        assert!(!salida.contains("supersecreta123"));

        assert!(salida.contains("[OCULTA]"));
    }
}
