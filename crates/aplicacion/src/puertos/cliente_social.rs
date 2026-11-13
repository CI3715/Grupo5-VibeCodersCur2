use std::fmt;
use std::future::Future;

/// Usuario tal como lo devuelve el servidor (POST /usuarios y GET /usuarios/yo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsuarioSocial {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub fecha_alta: String,
}

/// Datos para crear una cuenta en el servidor.
///
/// No deriva `Debug`: si alguien la imprime en un log, la contraseña no
/// debe aparecer.
#[derive(Clone)]
pub struct SolicitudRegistroUsuario {
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub correo: String,
    pub contrasena: String,
}

impl fmt::Debug for SolicitudRegistroUsuario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SolicitudRegistroUsuario")
            .field("nombre_usuario", &self.nombre_usuario)
            .field("nombre_visible", &self.nombre_visible)
            .field("correo", &self.correo)
            .field("contrasena", &"***")
            .finish()
    }
}

/// Token emitido por POST /sesiones. `vence_en` es RFC 3339 ("2026-11-08T15:00:00Z").
#[derive(Clone, PartialEq, Eq)]
pub struct SesionEmitida {
    pub token: String,
    pub vence_en: String,
}

impl fmt::Debug for SesionEmitida {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SesionEmitida")
            .field("token", &"***")
            .field("vence_en", &self.vence_en)
            .finish()
    }
}

/// Lo que puede salir mal al hablar con el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorClienteSocial {
    /// No hubo respuesta: servidor apagado, sin red o tiempo agotado.
    SinConexion,

    /// El servidor rechazó la petición (400, 401, 409) con su formato único
    /// de error `{ codigo, mensaje, campo? }`.
    Rechazada {
        estado: u16,
        codigo: String,
        mensaje: String,
        campo: Option<String>,
    },

    /// Respuesta que no corresponde al contrato (5xx, cuerpo inválido...).
    /// El texto es para el log, nunca para la interfaz.
    Inesperada(String),
}

impl ErrorClienteSocial {
    /// true si el servidor respondió 401: el token no sirve (vencido,
    /// alterado) o las credenciales son incorrectas.
    pub fn es_no_autorizado(&self) -> bool {
        matches!(self, Self::Rechazada { estado: 401, .. })
    }
}

/// Método HTTP de una petición social.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetodoHttp {
    Get,
    Post,
    Delete,
}

/// Petición a una ruta protegida del servidor (amistades, grupos, gastos).
/// `cuerpo` es JSON ya armado; `ruta` incluye la consulta si la hay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeticionSocial {
    pub metodo: MetodoHttp,
    pub ruta: String,
    pub cuerpo: Option<String>,
}

/// Puerto hacia el servidor: es la única puerta de la app hacia la red social.
///
/// Solo viajan datos del usuario (registro, credenciales, token); nunca
/// cuentas, movimientos, tasas ni saldos (INV-16).
///
/// Los métodos devuelven futuros `Send` para que los comandos asíncronos de
/// Tauri puedan esperarlos en cualquier hilo.
pub trait ClienteSocial {
    fn registrar_usuario(
        &self,
        solicitud: &SolicitudRegistroUsuario,
    ) -> impl Future<Output = Result<UsuarioSocial, ErrorClienteSocial>> + Send;

    fn iniciar_sesion(
        &self,
        correo: &str,
        contrasena: &str,
    ) -> impl Future<Output = Result<SesionEmitida, ErrorClienteSocial>> + Send;

    /// GET /usuarios/yo con `Authorization: Bearer <token>`.
    fn obtener_perfil(
        &self,
        token: &str,
    ) -> impl Future<Output = Result<UsuarioSocial, ErrorClienteSocial>> + Send;

    /// Llama a una ruta protegida con `Authorization: Bearer <token>` y
    /// devuelve el cuerpo JSON de la respuesta (`"null"` si viene vacío).
    /// Lo compartido (amistades, grupos, gastos) solo vive en el servidor:
    /// la app no lo interpreta, lo muestra.
    fn llamar_autenticado(
        &self,
        token: &str,
        peticion: &PeticionSocial,
    ) -> impl Future<Output = Result<String, ErrorClienteSocial>> + Send;
}
