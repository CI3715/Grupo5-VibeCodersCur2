use thiserror::Error;

/// Errores que la capa de aplicación necesita distinguir al cifrar o
/// descifrar archivos/lotes del libro.
///
/// Los detalles concretos de Argon2id, XChaCha20-Poly1305, AES-GCM, etc.
/// pertenecen al adaptador y no se filtran hacia los casos de uso.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCifradoLibro {
    /// La frase no permite autenticar el contenido, o el archivo fue
    /// modificado/corrompido.
    #[error("La frase es incorrecta o el contenido está dañado.")]
    FraseIncorrectaOContenidoDanado,

    /// El encabezado indica una versión o algoritmo que esta aplicación
    /// todavía no entiende.
    #[error("La versión del contenido cifrado no está soportada.")]
    VersionNoSoportada,

    /// El contenido no tiene una estructura cifrada válida.
    #[error("El contenido cifrado no es válido.")]
    ArchivoInvalido,

    /// Fallo interno del adaptador criptográfico.
    #[error("Ocurrió un error interno durante el cifrado.")]
    Interno,
}

/// Puerto criptográfico utilizado por exportación, importación y
/// sincronización del libro.
///
/// La capa de aplicación solo maneja bytes y una frase. No conoce ni
/// configura directamente Argon2id, salts, nonces o algoritmos AEAD.
pub trait CifradorLibro {
    /// Cifra todo el contenido y devuelve el archivo/lote cifrado completo.
    fn cifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifradoLibro>;

    /// Autentica y descifra todo el contenido.
    ///
    /// Nunca debe devolver plaintext parcial: si la autenticación falla,
    /// devuelve un error y no entrega ningún byte.
    fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifradoLibro>;
}
