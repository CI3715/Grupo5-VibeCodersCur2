use async_trait::async_trait;
use thiserror::Error;

use crate::dominio::Usuario;

/// Error común del repositorio de usuarios.
///
/// Los duplicados se distinguen aquí porque RegistrarUsuario
/// debe poder traducirlos posteriormente a un HTTP 409 indicando
/// exactamente qué campo produjo el conflicto.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioUsuarios {
    #[error("El nombre de usuario ya está registrado.")]
    NombreUsuarioDuplicado,

    #[error("El correo ya está registrado.")]
    CorreoDuplicado,

    #[error("Ocurrió un error interno al acceder a los usuarios.")]
    Interno,
}

/// Puerto de persistencia de usuarios.
///
/// La aplicación solamente conoce este contrato.
/// Seijas implementará posteriormente este trait con Postgres/sqlx.
#[async_trait]
pub trait RepositorioUsuarios: Send + Sync {
    /// Busca un usuario por su identificador.
    async fn buscar_por_id(&self, id: &str) -> Result<Option<Usuario>, ErrorRepositorioUsuarios>;

    /// Busca por nombre de usuario.
    async fn buscar_por_nombre_usuario(
        &self,
        nombre_usuario: &str,
    ) -> Result<Option<Usuario>, ErrorRepositorioUsuarios>;

    /// Busca por correo normalizado.
    ///
    /// La implementación real debe respetar la comparación
    /// sin distinguir mayúsculas y minúsculas.
    async fn buscar_por_correo(
        &self,
        correo: &str,
    ) -> Result<Option<Usuario>, ErrorRepositorioUsuarios>;

    /// Guarda un usuario nuevo.
    ///
    /// Además de las comprobaciones realizadas previamente por
    /// RegistrarUsuario, la implementación real debe traducir
    /// las restricciones UNIQUE de Postgres a los errores
    /// NombreUsuarioDuplicado o CorreoDuplicado.
    async fn guardar(&self, usuario: &Usuario) -> Result<(), ErrorRepositorioUsuarios>;
}

/// Error interno del adaptador que protege contraseñas.
///
/// Nunca incluye la contraseña ni detalles sensibles.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorHasher {
    #[error("No se pudo proteger la contraseña.")]
    Interno,
}

/// Puerto encargado de proteger y verificar contraseñas.
///
/// Rojas implementará este contrato utilizando Argon2.
/// La aplicación nunca conoce Argon2 directamente.
pub trait HasherContrasenas: Send + Sync {
    /// Produce un hash no recuperable de la contraseña.
    fn hashear(&self, contrasena: &str) -> Result<String, ErrorHasher>;

    /// Comprueba una contraseña contra un hash almacenado.
    fn verificar(&self, contrasena: &str, hash: &str) -> Result<bool, ErrorHasher>;
}

/// Resultado de emitir un token de sesión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenEmitido {
    pub token: String,
    pub vence_en: String,
}

/// Identidad recuperada de un token válido.
///
/// El token solamente necesita identificar al usuario.
/// Ningún dato financiero forma parte del token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentidadToken {
    pub usuario_id: String,
}

/// Errores que puede producir la verificación de tokens.
///
/// Distinguimos Vencido para que posteriormente la aplicación
/// cliente pueda mostrar "Tu sesión venció..." cuando corresponda.
/// En las rutas protegidas, tanto Invalido como Vencido terminan
/// respondiendo HTTP 401.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorToken {
    #[error("El token no es válido.")]
    Invalido,

    #[error("El token está vencido.")]
    Vencido,

    #[error("No se pudo procesar el token.")]
    Interno,
}

/// Puerto para emitir y verificar claves de acceso temporales.
///
/// Rojas implementará este contrato con JWT.
/// El secreto y la vigencia pertenecen al adaptador y deberán
/// provenir de variables de entorno.
pub trait EmisorTokens: Send + Sync {
    /// Emite un token para un usuario.
    ///
    /// `ahora` viene del puerto Reloj para que la lógica pueda
    /// probarse sin depender del reloj real del sistema.
    fn emitir(&self, usuario_id: &str, ahora: &str) -> Result<TokenEmitido, ErrorToken>;

    /// Verifica un token y recupera la identidad asociada.
    fn verificar(&self, token: &str, ahora: &str) -> Result<IdentidadToken, ErrorToken>;
}

/// Puerto para obtener el momento actual.
///
/// Permite que las pruebas utilicen una fecha fija.
pub trait Reloj: Send + Sync {
    fn ahora(&self) -> String;
}

/// Puerto para generar identificadores.
///
/// Evita que RegistrarUsuario dependa directamente de UUID.
pub trait GeneradorIds: Send + Sync {
    fn generar(&self) -> String;
}
