use std::future::{Future, ready};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::puertos::{
    ClienteSocial, ErrorClienteSocial, PeticionSocial, SesionEmitida, SolicitudRegistroUsuario,
    UsuarioSocial,
};

/// Servidor social en memoria para probar los casos de uso de sesión.
///
/// Reproduce las respuestas del contrato HTTP (201, 400, 401, 409) sin red.
pub struct ClienteSocialFalso {
    usuarios: Mutex<Vec<(UsuarioSocial, String)>>,
    vence_en: String,
    sin_conexion: AtomicBool,
    tokens_invalidos: AtomicBool,
    respuesta_social: Mutex<Result<String, ErrorClienteSocial>>,
    ultima_peticion: Mutex<Option<(String, PeticionSocial)>>,
}

impl ClienteSocialFalso {
    /// Los tokens que emita vencerán en `vence_en` (RFC 3339).
    pub fn nuevo(vence_en: impl Into<String>) -> Self {
        Self {
            usuarios: Mutex::new(Vec::new()),
            vence_en: vence_en.into(),
            sin_conexion: AtomicBool::new(false),
            tokens_invalidos: AtomicBool::new(false),
            respuesta_social: Mutex::new(Ok("null".to_string())),
            ultima_peticion: Mutex::new(None),
        }
    }

    /// Lo que responderán las rutas protegidas (`llamar_autenticado`).
    pub fn responder_social(&self, respuesta: Result<String, ErrorClienteSocial>) {
        *self.respuesta_social.lock().unwrap() = respuesta;
    }

    /// Token y petición de la última llamada a una ruta protegida.
    pub fn ultima_peticion(&self) -> Option<(String, PeticionSocial)> {
        self.ultima_peticion.lock().unwrap().clone()
    }

    /// Simula el servidor apagado (o sin red).
    pub fn apagar(&self, apagado: bool) {
        self.sin_conexion.store(apagado, Ordering::SeqCst);
    }

    /// Desde ahora el servidor responde 401 a cualquier token, como si hubiera
    /// vencido o lo hubieran alterado.
    pub fn invalidar_tokens(&self) {
        self.tokens_invalidos.store(true, Ordering::SeqCst);
    }

    fn rechazo(
        estado: u16,
        codigo: &str,
        mensaje: &str,
        campo: Option<&str>,
    ) -> ErrorClienteSocial {
        ErrorClienteSocial::Rechazada {
            estado,
            codigo: codigo.to_string(),
            mensaje: mensaje.to_string(),
            campo: campo.map(str::to_string),
        }
    }

    fn registrar(&self, s: &SolicitudRegistroUsuario) -> Result<UsuarioSocial, ErrorClienteSocial> {
        if self.sin_conexion.load(Ordering::SeqCst) {
            return Err(ErrorClienteSocial::SinConexion);
        }
        if s.contrasena.chars().count() < 10 {
            return Err(Self::rechazo(
                400,
                "datos_invalidos",
                "La contraseña debe tener al menos 10 caracteres.",
                Some("contrasena"),
            ));
        }

        let mut usuarios = self.usuarios.lock().unwrap();
        let correo = s.correo.trim().to_lowercase();
        if usuarios
            .iter()
            .any(|(u, _)| u.nombre_usuario == s.nombre_usuario)
        {
            return Err(Self::rechazo(
                409,
                "nombre_usuario_duplicado",
                "Ese nombre de usuario ya está en uso.",
                Some("nombre_usuario"),
            ));
        }
        if usuarios.iter().any(|(u, _)| u.correo == correo) {
            return Err(Self::rechazo(
                409,
                "correo_duplicado",
                "Ese correo ya está registrado.",
                Some("correo"),
            ));
        }

        let usuario = UsuarioSocial {
            id: format!("usuario-{}", usuarios.len() + 1),
            nombre_usuario: s.nombre_usuario.clone(),
            nombre_visible: s.nombre_visible.clone(),
            correo,
            fecha_alta: "2026-11-08T12:00:00Z".to_string(),
        };
        usuarios.push((usuario.clone(), s.contrasena.clone()));
        Ok(usuario)
    }

    fn sesion(&self, correo: &str, contrasena: &str) -> Result<SesionEmitida, ErrorClienteSocial> {
        if self.sin_conexion.load(Ordering::SeqCst) {
            return Err(ErrorClienteSocial::SinConexion);
        }
        let correo = correo.trim().to_lowercase();
        self.usuarios
            .lock()
            .unwrap()
            .iter()
            .find(|(u, clave)| u.correo == correo && clave == contrasena)
            .map(|(u, _)| SesionEmitida {
                token: format!("token-{}", u.id),
                vence_en: self.vence_en.clone(),
            })
            .ok_or_else(|| {
                Self::rechazo(
                    401,
                    "credenciales_invalidas",
                    "Correo o contraseña incorrectos.",
                    None,
                )
            })
    }

    fn perfil(&self, token: &str) -> Result<UsuarioSocial, ErrorClienteSocial> {
        if self.sin_conexion.load(Ordering::SeqCst) {
            return Err(ErrorClienteSocial::SinConexion);
        }
        let token_invalido = || {
            Self::rechazo(
                401,
                "token_invalido",
                "El token de acceso no es válido.",
                None,
            )
        };
        if self.tokens_invalidos.load(Ordering::SeqCst) {
            return Err(token_invalido());
        }
        let id = token.strip_prefix("token-").ok_or_else(token_invalido)?;
        self.usuarios
            .lock()
            .unwrap()
            .iter()
            .find(|(u, _)| u.id == id)
            .map(|(u, _)| u.clone())
            .ok_or_else(token_invalido)
    }
}

impl ClienteSocialFalso {
    fn social(&self, token: &str, peticion: &PeticionSocial) -> Result<String, ErrorClienteSocial> {
        if self.sin_conexion.load(Ordering::SeqCst) {
            return Err(ErrorClienteSocial::SinConexion);
        }
        if self.tokens_invalidos.load(Ordering::SeqCst) {
            return Err(Self::rechazo(
                401,
                "token_vencido",
                "El token de acceso está vencido.",
                None,
            ));
        }
        *self.ultima_peticion.lock().unwrap() = Some((token.to_string(), peticion.clone()));
        self.respuesta_social.lock().unwrap().clone()
    }
}

impl ClienteSocial for ClienteSocialFalso {
    fn registrar_usuario(
        &self,
        solicitud: &SolicitudRegistroUsuario,
    ) -> impl Future<Output = Result<UsuarioSocial, ErrorClienteSocial>> + Send {
        ready(self.registrar(solicitud))
    }

    fn iniciar_sesion(
        &self,
        correo: &str,
        contrasena: &str,
    ) -> impl Future<Output = Result<SesionEmitida, ErrorClienteSocial>> + Send {
        ready(self.sesion(correo, contrasena))
    }

    fn obtener_perfil(
        &self,
        token: &str,
    ) -> impl Future<Output = Result<UsuarioSocial, ErrorClienteSocial>> + Send {
        ready(self.perfil(token))
    }

    fn llamar_autenticado(
        &self,
        token: &str,
        peticion: &PeticionSocial,
    ) -> impl Future<Output = Result<String, ErrorClienteSocial>> + Send {
        ready(self.social(token, peticion))
    }
}
