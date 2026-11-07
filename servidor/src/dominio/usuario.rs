use std::fmt;

use thiserror::Error;

/// Usuario registrado en el servidor.
///
/// La contraseña en texto plano nunca forma parte del Usuario.
/// Únicamente conservamos el hash generado por el puerto
/// de hashing de la capa de aplicación.
#[derive(Clone, PartialEq, Eq)]
pub struct Usuario {
    id: String,
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    hash_contrasena: String,
    fecha_alta: String,
}

/// Implementamos Debug manualmente para evitar que el hash
/// de la contraseña termine accidentalmente en logs.
///
/// Aunque el hash no sea la contraseña original, tampoco
/// necesitamos exponerlo al depurar un Usuario.
impl fmt::Debug for Usuario {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Usuario")
            .field("id", &self.id)
            .field("nombre_usuario", &self.nombre_usuario)
            .field("nombre_visible", &self.nombre_visible)
            .field("correo", &self.correo)
            .field("hash_contrasena", &"[OCULTO]")
            .field("fecha_alta", &self.fecha_alta)
            .finish()
    }
}

/// Contraseña en texto plano recibida durante registro
/// o inicio de sesión.
///
/// Se encapsula para evitar que un `Debug` accidental
/// revele su contenido.
#[derive(Clone, PartialEq, Eq)]
pub struct Contrasena(String);

impl fmt::Debug for Contrasena {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Contrasena([OCULTA])")
    }
}

/// Errores de validación del usuario.
///
/// Cada error sabe a qué campo pertenece para que después
/// las rutas HTTP puedan responder con:
///
/// { codigo, mensaje, campo }
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorUsuario {
    #[error("El nombre de usuario debe tener entre 3 y 30 caracteres.")]
    NombreUsuarioLongitud,

    #[error(
        "El nombre de usuario solo puede contener letras minúsculas, dígitos, punto y guion bajo."
    )]
    NombreUsuarioFormato,

    #[error("El nombre visible es obligatorio.")]
    NombreVisibleVacio,

    #[error("El correo es obligatorio.")]
    CorreoVacio,

    #[error("El correo no tiene un formato válido.")]
    CorreoInvalido,

    #[error("La contraseña debe tener al menos 10 caracteres.")]
    ContrasenaCorta,
}

impl ErrorUsuario {
    /// Campo asociado al error para mostrarlo
    /// junto al input correspondiente.
    pub fn campo(&self) -> &'static str {
        match self {
            ErrorUsuario::NombreUsuarioLongitud | ErrorUsuario::NombreUsuarioFormato => {
                "nombre_usuario"
            }

            ErrorUsuario::NombreVisibleVacio => "nombre_visible",

            ErrorUsuario::CorreoVacio | ErrorUsuario::CorreoInvalido => "correo",

            ErrorUsuario::ContrasenaCorta => "contrasena",
        }
    }
}

impl Contrasena {
    /// Valida una contraseña recibida en texto plano.
    ///
    /// No modificamos ni hacemos trim del contenido:
    /// la contraseña que se valide debe ser exactamente
    /// la que posteriormente se envíe al hasher.
    pub fn nueva(valor: String) -> Result<Self, ErrorUsuario> {
        if valor.chars().count() < 10 {
            return Err(ErrorUsuario::ContrasenaCorta);
        }

        Ok(Self(valor))
    }

    /// Permite que exclusivamente la lógica que necesita
    /// verificar o hashear la contraseña acceda al valor.
    pub fn valor(&self) -> &str {
        &self.0
    }
}

impl Usuario {
    /// Crea un usuario ya validado para ser almacenado.
    ///
    /// `hash_contrasena` debe haber sido generado previamente
    /// por el puerto de hashing de la capa de aplicación.

    /// Valida y normaliza los datos públicos recibidos
    /// durante el registro.
    ///
    /// Se ejecuta antes de consultar duplicados o generar
    /// el hash de la contraseña.
    pub fn validar_datos_registro(
        nombre_usuario: &str,
        nombre_visible: &str,
        correo: &str,
    ) -> Result<(String, String, String), ErrorUsuario> {
        validar_nombre_usuario(nombre_usuario)?;

        let nombre_visible = validar_nombre_visible(nombre_visible)?;

        let correo = normalizar_correo(correo)?;

        Ok((nombre_usuario.to_string(), nombre_visible, correo))
    }

    pub fn nuevo(
        id: String,
        nombre_usuario: String,
        nombre_visible: String,
        correo: String,
        hash_contrasena: String,
        fecha_alta: String,
    ) -> Result<Self, ErrorUsuario> {
        // Reutilizamos exactamente las mismas reglas
        // aplicadas durante el registro.
        let (nombre_usuario, nombre_visible, correo) =
            Self::validar_datos_registro(&nombre_usuario, &nombre_visible, &correo)?;
        Ok(Self {
            id,
            nombre_usuario,
            nombre_visible,
            correo,
            hash_contrasena,
            fecha_alta,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn nombre_usuario(&self) -> &str {
        &self.nombre_usuario
    }

    pub fn nombre_visible(&self) -> &str {
        &self.nombre_visible
    }

    pub fn correo(&self) -> &str {
        &self.correo
    }

    /// Este valor será usado por IniciarSesion para
    /// verificar la contraseña mediante el puerto Hasher.
    pub fn hash_contrasena(&self) -> &str {
        &self.hash_contrasena
    }

    pub fn fecha_alta(&self) -> &str {
        &self.fecha_alta
    }
}

/// Valida el nombre de usuario.
///
/// Reglas:
/// - 3 a 30 caracteres.
/// - letras minúsculas ASCII.
/// - dígitos.
/// - punto.
/// - guion bajo.
fn validar_nombre_usuario(valor: &str) -> Result<(), ErrorUsuario> {
    let longitud = valor.chars().count();

    if !(3..=30).contains(&longitud) {
        return Err(ErrorUsuario::NombreUsuarioLongitud);
    }

    let formato_valido = valor.chars().all(|caracter| {
        caracter.is_ascii_lowercase()
            || caracter.is_ascii_digit()
            || caracter == '.'
            || caracter == '_'
    });

    if !formato_valido {
        return Err(ErrorUsuario::NombreUsuarioFormato);
    }

    Ok(())
}

/// Valida y limpia el nombre visible.
///
/// Solo exigimos que exista contenido distinto
/// de espacios en blanco.
fn validar_nombre_visible(valor: &str) -> Result<String, ErrorUsuario> {
    let limpio = valor.trim();

    if limpio.is_empty() {
        return Err(ErrorUsuario::NombreVisibleVacio);
    }

    Ok(limpio.to_string())
}

/// Normaliza y valida un correo.
///
/// La comparación de correos debe ignorar mayúsculas,
/// por lo que almacenamos siempre la versión en minúsculas.
pub fn normalizar_correo(valor: &str) -> Result<String, ErrorUsuario> {
    let correo = valor.trim().to_lowercase();

    if correo.is_empty() {
        return Err(ErrorUsuario::CorreoVacio);
    }

    // No aceptamos espacios dentro del correo.
    if correo.chars().any(char::is_whitespace) {
        return Err(ErrorUsuario::CorreoInvalido);
    }

    let mut partes = correo.split('@');

    let local = partes.next();
    let dominio = partes.next();

    // Debe existir exactamente un @.
    if local.is_none() || dominio.is_none() || partes.next().is_some() {
        return Err(ErrorUsuario::CorreoInvalido);
    }

    let local = local.unwrap();
    let dominio = dominio.unwrap();

    if local.is_empty() || dominio.is_empty() {
        return Err(ErrorUsuario::CorreoInvalido);
    }

    // Exigimos un dominio con al menos un punto,
    // por ejemplo: correo.com.
    if !dominio.contains('.') {
        return Err(ErrorUsuario::CorreoInvalido);
    }

    // Evita formatos como:
    // usuario@.com
    // usuario@correo.
    if dominio.starts_with('.') || dominio.ends_with('.') {
        return Err(ErrorUsuario::CorreoInvalido);
    }

    Ok(correo)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usuario_valido() -> Result<Usuario, ErrorUsuario> {
        Usuario::nuevo(
            "usuario-1".to_string(),
            "daniela_01".to_string(),
            "Daniela".to_string(),
            "Daniela@Ejemplo.COM".to_string(),
            "hash-falso".to_string(),
            "2026-11-07T12:00:00Z".to_string(),
        )
    }

    #[test]
    fn crea_un_usuario_valido_y_normaliza_el_correo() {
        let usuario = usuario_valido().unwrap();

        assert_eq!(usuario.nombre_usuario(), "daniela_01");

        assert_eq!(usuario.nombre_visible(), "Daniela");

        assert_eq!(usuario.correo(), "daniela@ejemplo.com");
    }

    #[test]
    fn rechaza_nombre_de_usuario_muy_corto() {
        let error = Usuario::nuevo(
            "id".to_string(),
            "ab".to_string(),
            "Daniela".to_string(),
            "daniela@ejemplo.com".to_string(),
            "hash".to_string(),
            "fecha".to_string(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorUsuario::NombreUsuarioLongitud);

        assert_eq!(error.campo(), "nombre_usuario");
    }

    #[test]
    fn rechaza_nombre_de_usuario_muy_largo() {
        let nombre = "a".repeat(31);

        let error = Usuario::nuevo(
            "id".to_string(),
            nombre,
            "Daniela".to_string(),
            "daniela@ejemplo.com".to_string(),
            "hash".to_string(),
            "fecha".to_string(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorUsuario::NombreUsuarioLongitud);
    }

    #[test]
    fn rechaza_caracteres_invalidos_en_nombre_usuario() {
        for nombre in ["Daniela", "daniela-01", "daniela!", "daniela 01"] {
            let error = Usuario::nuevo(
                "id".to_string(),
                nombre.to_string(),
                "Daniela".to_string(),
                "daniela@ejemplo.com".to_string(),
                "hash".to_string(),
                "fecha".to_string(),
            )
            .unwrap_err();

            assert_eq!(error, ErrorUsuario::NombreUsuarioFormato);
        }
    }

    #[test]
    fn acepta_los_caracteres_permitidos_en_nombre_usuario() {
        let usuario = Usuario::nuevo(
            "id".to_string(),
            "daniela.01_test".to_string(),
            "Daniela".to_string(),
            "daniela@ejemplo.com".to_string(),
            "hash".to_string(),
            "fecha".to_string(),
        )
        .unwrap();

        assert_eq!(usuario.nombre_usuario(), "daniela.01_test");
    }

    #[test]
    fn rechaza_nombre_visible_vacio() {
        let error = Usuario::nuevo(
            "id".to_string(),
            "daniela".to_string(),
            "   ".to_string(),
            "daniela@ejemplo.com".to_string(),
            "hash".to_string(),
            "fecha".to_string(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorUsuario::NombreVisibleVacio);

        assert_eq!(error.campo(), "nombre_visible");
    }

    #[test]
    fn rechaza_correo_mal_formado() {
        for correo in [
            "correo-invalido",
            "@ejemplo.com",
            "daniela@",
            "daniela@ejemplo",
            "daniela@@ejemplo.com",
        ] {
            let error = Usuario::nuevo(
                "id".to_string(),
                "daniela".to_string(),
                "Daniela".to_string(),
                correo.to_string(),
                "hash".to_string(),
                "fecha".to_string(),
            )
            .unwrap_err();

            assert_eq!(error, ErrorUsuario::CorreoInvalido);

            assert_eq!(error.campo(), "correo");
        }
    }

    #[test]
    fn rechaza_correo_vacio() {
        let error = Usuario::nuevo(
            "id".to_string(),
            "daniela".to_string(),
            "Daniela".to_string(),
            "   ".to_string(),
            "hash".to_string(),
            "fecha".to_string(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorUsuario::CorreoVacio);
    }

    #[test]
    fn rechaza_contrasena_de_menos_de_diez_caracteres() {
        let error = Contrasena::nueva("123456789".to_string()).unwrap_err();

        assert_eq!(error, ErrorUsuario::ContrasenaCorta);

        assert_eq!(error.campo(), "contrasena");
    }

    #[test]
    fn acepta_contrasena_de_diez_caracteres() {
        assert!(Contrasena::nueva("1234567890".to_string()).is_ok());
    }

    #[test]
    fn debug_de_contrasena_no_revela_el_valor() {
        let contrasena = Contrasena::nueva("supersecreta123".to_string()).unwrap();

        let salida = format!("{contrasena:?}");

        assert!(!salida.contains("supersecreta123"));

        assert!(salida.contains("[OCULTA]"));
    }

    #[test]
    fn debug_de_usuario_no_revela_el_hash() {
        let usuario = usuario_valido().unwrap();

        let salida = format!("{usuario:?}");

        assert!(!salida.contains("hash-falso"));
    }
}
