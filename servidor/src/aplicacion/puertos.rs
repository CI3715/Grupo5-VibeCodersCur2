use async_trait::async_trait;
use thiserror::Error;

use crate::dominio::{EstadoMiembroGrupo, GastoGrupo, Grupo, MiembroGrupo, Usuario};

/// Error común del repositorio de usuarios.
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

/// Errores del repositorio de grupos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioGrupos {
    #[error("El grupo ya existe.")]
    GrupoDuplicado,

    #[error("Ocurrió un error interno al acceder a los grupos.")]
    Interno,
}

/// Persistencia de grupos compartidos.
#[async_trait]
pub trait RepositorioGrupos: Send + Sync {
    /// Guarda un grupo nuevo.
    async fn crear(&self, grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos>;

    /// Busca un grupo por su identificador.
    async fn buscar_por_id(&self, grupo_id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos>;
}

/// Errores del repositorio de miembros e invitaciones.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioMiembros {
    #[error("El usuario ya pertenece al grupo o ya tiene una invitación.")]
    RelacionDuplicada,

    #[error("No se encontró la relación del usuario con el grupo.")]
    MiembroNoEncontrado,

    #[error("La invitación al grupo ya fue respondida.")]
    InvitacionYaRespondida,

    #[error("Ocurrió un error interno al acceder a los miembros del grupo.")]
    Interno,
}

/// Persistencia de miembros e invitaciones de grupo.
///
/// `es_miembro_aceptado` solo devuelve true para Aceptado.
#[async_trait]
pub trait RepositorioMiembros: Send + Sync {
    /// Crea la relación inicial entre usuario y grupo.
    ///
    /// Puede representar:
    /// - al creador ya Aceptado;
    /// - una invitación Pendiente.
    async fn crear(&self, miembro: &MiembroGrupo) -> Result<(), ErrorRepositorioMiembros>;

    /// Obtiene la relación concreta de un usuario con un grupo.
    async fn buscar(
        &self,
        grupo_id: &str,
        usuario_id: &str,
    ) -> Result<Option<MiembroGrupo>, ErrorRepositorioMiembros>;

    /// Lista todas las relaciones asociadas a un grupo.
    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<MiembroGrupo>, ErrorRepositorioMiembros>;

    /// Lista grupos aceptados, pendientes o rechazados
    /// relacionados con un usuario.
    ///
    /// El caso de uso decidirá cuáles mostrar.
    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<MiembroGrupo>, ErrorRepositorioMiembros>;

    /// Cambia una invitación pendiente a Aceptado o Rechazado.
    ///
    /// No debe permitir responder nuevamente una invitación
    /// que ya dejó de estar Pendiente.
    async fn actualizar_estado(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        estado: EstadoMiembroGrupo,
    ) -> Result<(), ErrorRepositorioMiembros>;

    /// Comprueba autorización de miembro.
    ///
    /// Debe devolver false para:
    /// - usuario ajeno;
    /// - invitación Pendiente;
    /// - invitación Rechazada.
    async fn es_miembro_aceptado(
        &self,
        grupo_id: &str,
        usuario_id: &str,
    ) -> Result<bool, ErrorRepositorioMiembros>;
}

/// Errores del repositorio de gastos compartidos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioGastos {
    #[error("El gasto ya existe.")]
    GastoDuplicado,

    #[error("Ocurrió un error interno al acceder a los gastos.")]
    Interno,
}

/// Persistencia de gastos de grupo.
///
/// `GastoGrupo` ya contiene las partes definitivas calculadas
/// por el servidor mediante el crate `division`.
#[async_trait]
pub trait RepositorioGastos: Send + Sync {
    /// Guarda un gasto y sus partes.
    async fn crear(&self, gasto: &GastoGrupo) -> Result<(), ErrorRepositorioGastos>;

    /// Devuelve todos los gastos asociados al grupo.
    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<GastoGrupo>, ErrorRepositorioGastos>;
}
