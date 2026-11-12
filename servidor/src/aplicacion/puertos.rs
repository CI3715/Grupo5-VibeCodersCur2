use async_trait::async_trait;
use rust_decimal::Decimal;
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

// ============================================================================
// PROVISIONAL — Entrega 6 (amistades, grupos, miembros, gastos).
//
// Jose (amistades) y Daniela (grupos/miembros/gastos) todavía no habían
// subido sus casos de uso cuando Seijas necesitó estos puertos para escribir
// y probar los repositorios de Postgres. Estas firmas son un punto de
// partida razonable, no un contrato cerrado: si tu caso de uso necesita otra
// forma, ajústala aquí y en el `infraestructura/*_postgres.rs` correspondiente
// (nada más del proyecto depende todavía de estos traits).
// ============================================================================

/// Estado de una solicitud de amistad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoAmistad {
    Pendiente,
    Aceptada,
    Rechazada,
    Eliminada,
}

/// Una amistad (o solicitud) entre dos usuarios.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amistad {
    pub id: String,
    pub emisor_id: String,
    pub destinatario_id: String,
    pub estado: EstadoAmistad,
    pub fecha_alta: String,
    pub fecha_actualizacion: String,
}

/// Error común del repositorio de amistades.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioAmistades {
    #[error("Ya existe una invitación pendiente entre estos usuarios.")]
    InvitacionPendienteDuplicada,

    #[error("Ya son amigos.")]
    YaSonAmigos,

    #[error("Ocurrió un error interno al acceder a las amistades.")]
    Interno,
}

/// Puerto de persistencia de amistades. PROVISIONAL: ver nota arriba — es
/// Jose quien debería confirmar o ajustar esta firma.
#[async_trait]
pub trait RepositorioAmistades: Send + Sync {
    /// Guarda una invitación nueva (estado Pendiente). El id y las fechas
    /// ya vienen generados por el caso de uso, igual que en
    /// `RepositorioUsuarios::guardar`.
    async fn crear(&self, amistad: &Amistad) -> Result<(), ErrorRepositorioAmistades>;

    /// Cambia el estado de una amistad existente (aceptar, rechazar o
    /// eliminar). Eliminar nunca afecta grupos ni gastos.
    async fn actualizar_estado(
        &self,
        id: &str,
        estado: EstadoAmistad,
    ) -> Result<(), ErrorRepositorioAmistades>;

    async fn buscar_por_id(&self, id: &str) -> Result<Option<Amistad>, ErrorRepositorioAmistades>;

    /// Todas las amistades (en cualquier estado) donde participa `usuario_id`.
    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Amistad>, ErrorRepositorioAmistades>;

    /// `true` si existe una amistad aceptada entre ambos usuarios.
    async fn son_amigos(
        &self,
        usuario_a: &str,
        usuario_b: &str,
    ) -> Result<bool, ErrorRepositorioAmistades>;
}

/// Un grupo de gastos compartidos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    /// Texto libre: fecha o nombre de la actividad del grupo (ej. "Viaje a
    /// Mérida, marzo"). El enunciado dice "fecha o actividad" sin precisar
    /// el formato — Daniela puede acotarlo si su caso de uso necesita otra
    /// cosa (una fecha real, por ejemplo).
    pub fecha_actividad: Option<String>,
    pub creador_id: String,
    pub fecha_alta: String,
}

/// Error común del repositorio de grupos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioGrupos {
    #[error("Ocurrió un error interno al acceder a los grupos.")]
    Interno,
}

/// Puerto de persistencia de grupos. PROVISIONAL: ver nota arriba — es
/// Daniela quien debería confirmar o ajustar esta firma.
#[async_trait]
pub trait RepositorioGrupos: Send + Sync {
    async fn crear(&self, grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos>;

    async fn buscar_por_id(&self, id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos>;

    /// Grupos donde `usuario_id` es miembro aceptado (no incluye
    /// invitaciones pendientes).
    async fn listar_por_miembro(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Grupo>, ErrorRepositorioGrupos>;
}

/// Rol de un miembro dentro de un grupo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RolMiembro {
    Administrador,
    Miembro,
}

/// Estado de la invitación de un miembro a un grupo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoMiembro {
    Invitado,
    Aceptado,
    Rechazado,
}

/// La relación entre un usuario y un grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miembro {
    pub grupo_id: String,
    pub usuario_id: String,
    pub rol: RolMiembro,
    pub estado: EstadoMiembro,
    pub fecha_alta: String,
    pub fecha_actualizacion: String,
}

/// Error común del repositorio de miembros.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioMiembros {
    #[error("El usuario ya es miembro de este grupo.")]
    YaEsMiembro,

    #[error("Ocurrió un error interno al acceder a los miembros.")]
    Interno,
}

/// Puerto de persistencia de miembros de grupo. PROVISIONAL: ver nota
/// arriba — es Daniela quien debería confirmar o ajustar esta firma,
/// especialmente cómo la usa para el 404 a quien no es miembro.
#[async_trait]
pub trait RepositorioMiembros: Send + Sync {
    async fn invitar(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        rol: RolMiembro,
    ) -> Result<(), ErrorRepositorioMiembros>;

    async fn responder(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        aceptar: bool,
    ) -> Result<(), ErrorRepositorioMiembros>;

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros>;

    /// Lista todas las relaciones de grupo asociadas a un usuario.
    ///
    /// Se utilizará principalmente para obtener invitaciones
    /// pendientes en GET /grupos.
    ///
    /// Tiene una implementación por defecto temporal para no romper
    /// el repositorio Postgres existente mientras Seijas adapta
    /// su implementación.
    async fn listar_por_usuario(
        &self,
        _usuario_id: &str,
    ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
        Err(ErrorRepositorioMiembros::Interno)
    }

    /// `true` solo si `usuario_id` está en estado Aceptado para `grupo_id`.
    /// Un invitado pendiente o rechazado cuenta como `false` — así Daniela
    /// puede usar esto directamente para el 404 de no-miembro.
    async fn es_miembro_aceptado(
        &self,
        grupo_id: &str,
        usuario_id: &str,
    ) -> Result<bool, ErrorRepositorioMiembros>;
}

/// Un gasto registrado en un grupo, con la regla de reparto usada.
///
/// `tipo_regla` reutiliza `division::TipoRegla` (ver crates/division, de
/// Rojas) para no duplicar ese enum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoGrupo {
    pub id: String,
    pub grupo_id: String,
    pub autor_id: String,
    pub concepto: String,
    pub monto: Decimal,
    pub fecha: String,
    pub pagador_id: String,
    pub tipo_regla: division::TipoRegla,
    pub fecha_alta: String,
}

/// La parte de un gasto que le corresponde a un participante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParteGasto {
    pub usuario_id: String,
    /// Porcentaje o monto indicado al crear el gasto (vacío en partes iguales).
    pub valor_indicado: Option<Decimal>,
    pub monto_final: Decimal,
    pub con_residuo: bool,
}

/// Error común del repositorio de gastos.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioGastos {
    #[error("Ocurrió un error interno al acceder a los gastos.")]
    Interno,
}

/// Puerto de persistencia de gastos de grupo. PROVISIONAL: ver nota
/// arriba — es Daniela quien debería confirmar o ajustar esta firma.
#[async_trait]
pub trait RepositorioGastos: Send + Sync {
    /// Guarda el gasto y todas sus partes en una sola transacción: si falla
    /// una parte, no debe quedar el gasto guardado a medias.
    async fn registrar(
        &self,
        gasto: &GastoGrupo,
        partes: &[ParteGasto],
    ) -> Result<(), ErrorRepositorioGastos>;

    async fn buscar_por_id(
        &self,
        id: &str,
    ) -> Result<Option<(GastoGrupo, Vec<ParteGasto>)>, ErrorRepositorioGastos>;

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<GastoGrupo>, ErrorRepositorioGastos>;
}
