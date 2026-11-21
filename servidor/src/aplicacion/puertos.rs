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
// Contratos de persistencia para las funciones compartidas de la Entrega 6.
// Mantener sincronizados los casos de uso y adaptadores al cambiar un puerto.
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

/// Puerto de persistencia de amistades.
#[async_trait]
pub trait RepositorioAmistades: Send + Sync {
    /// Guarda una invitación nueva (estado Pendiente). El id y las fechas
    /// ya vienen generados por el caso de uso, igual que en
    /// `RepositorioUsuarios::guardar`.
    async fn crear(&self, amistad: &Amistad) -> Result<(), ErrorRepositorioAmistades>;

    /// Cambia el estado solo si la amistad conserva `estado_esperado`.
    /// Devuelve `false` si otra operación ya cambió su estado.
    async fn actualizar_estado(
        &self,
        id: &str,
        estado_esperado: EstadoAmistad,
        estado: EstadoAmistad,
    ) -> Result<bool, ErrorRepositorioAmistades>;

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

/// Puerto de persistencia de grupos.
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

/// Puerto de persistencia de miembros de grupo.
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

/// Puerto de persistencia de gastos de grupo.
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

    /// Entrega 7 — PROVISIONAL: Daniela debe confirmar o ajustar esta firma
    /// y llamarla desde `RegistrarGastoGrupo` en vez de `registrar`.
    ///
    /// Hace, todo en una sola transacción: guarda el gasto y sus partes (lo
    /// mismo que `registrar`), agrega un evento al registro de cambios de
    /// cada participante que aparece en `partes` (a nadie más — un excluido
    /// de la división no recibe nada), y registra la clave de idempotencia.
    ///
    /// Es la única forma dyn-segura de garantizar la misma transacción:
    /// `RepositorioGastos` se usa como `Arc<dyn RepositorioGastos>`, así que
    /// no puede exponer un tipo de transacción genérico en el puerto (ver
    /// docs/adr/0002-base-de-datos-del-servidor.md).
    ///
    /// - Si `clave_idempotencia` es nueva: crea todo y devuelve `Creado`
    ///   (HTTP 201).
    /// - Si ya se usó con la misma `huella`: no crea nada nuevo y devuelve
    ///   `YaProcesado` con el gasto que ya existía (HTTP 200).
    /// - Si ya se usó con otra `huella`: devuelve
    ///   `ErrorRegistrarGastoIdempotente::ClaveConDatosDistintos` (HTTP 409).
    async fn registrar_idempotente(
        &self,
        usuario_id: &str,
        clave_idempotencia: &str,
        huella: &str,
        gasto: &GastoGrupo,
        partes: &[ParteGasto],
    ) -> Result<ResultadoRegistrarGasto, ErrorRegistrarGastoIdempotente>;
}

/// Resultado de [`RepositorioGastos::registrar_idempotente`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoRegistrarGasto {
    /// Se creó un gasto nuevo (HTTP 201). El caller ya tiene los datos
    /// (los mismos `gasto`/`partes` que pasó), no hace falta devolverlos.
    Creado,

    /// La clave de idempotencia ya se había usado con la misma huella
    /// (HTTP 200): no se creó nada nuevo, este es el gasto que ya existía.
    YaProcesado(Box<GastoGrupo>, Vec<ParteGasto>),
}

/// Error de [`RepositorioGastos::registrar_idempotente`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRegistrarGastoIdempotente {
    /// La clave de idempotencia ya se usó, pero con una huella distinta
    /// (HTTP 409): el caller está reutilizando la clave para otra petición.
    #[error("Esta clave de idempotencia ya se usó con datos distintos.")]
    ClaveConDatosDistintos,

    #[error(transparent)]
    Gastos(#[from] ErrorRepositorioGastos),
}

/// Un evento ya traducido para `GET /cambios`.
///
/// Entrega 7 — PROVISIONAL: `datos` es JSON serializado; la forma exacta de
/// ese JSON (qué campos trae el evento de un gasto de grupo) la define
/// Jose junto con el tipo de dominio `GastoDeGrupoAplicado` del lado de la
/// app — avísenme si hace falta cambiar algo de lo que guardé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cambio {
    pub id: String,
    pub posicion: i64,
    pub tipo: String,
    pub datos: serde_json::Value,
    pub creado_en: String,
}

/// Página de cambios devuelta por `GET /cambios`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoteCambios {
    pub cambios: Vec<Cambio>,
    /// Nuevo cursor: la posición del último cambio devuelto (o `desde` si
    /// no había ninguno).
    pub cursor: i64,
    pub hay_mas: bool,
}

/// Error común del repositorio de registro de cambios.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRepositorioRegistroCambios {
    #[error("Ocurrió un error interno al leer el registro de cambios.")]
    Interno,
}

/// Puerto de lectura del registro de cambios (`GET /cambios`). Entrega 7 —
/// PROVISIONAL: Daniela debe confirmar o ajustar esta firma.
#[async_trait]
pub trait RepositorioRegistroCambios: Send + Sync {
    /// Cambios de `usuario_id` con posición mayor que `desde`, en orden,
    /// como máximo `limite`. Nunca devuelve cambios de otro usuario. El
    /// caso de uso valida `desde`/`limite` y responde 400 si el cursor es
    /// inválido antes de llamar aquí — este puerto asume que ya son válidos.
    async fn leer_cambios(
        &self,
        usuario_id: &str,
        desde: i64,
        limite: u32,
    ) -> Result<LoteCambios, ErrorRepositorioRegistroCambios>;
}
