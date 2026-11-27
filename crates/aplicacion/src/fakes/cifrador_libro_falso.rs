use crate::puertos::{CifradorLibro, ErrorCifradoLibro};

/// Cifrador liviano exclusivamente para pruebas de casos de uso.
///
/// NO proporciona seguridad criptográfica.
///
/// Su propósito es comprobar la orquestación de SincronizarLibro sin hacer
/// que cada prueba ejecute Argon2id.
#[derive(Debug, Clone)]
pub struct CifradorLibroFalso {
    frase: String,
}

impl CifradorLibroFalso {
    pub fn nuevo(frase: impl Into<String>) -> Self {
        Self {
            frase: frase.into(),
        }
    }
}

impl CifradorLibro for CifradorLibroFalso {
    fn cifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifradoLibro> {
        if frase != self.frase {
            return Err(ErrorCifradoLibro::FraseIncorrectaOContenidoDanado);
        }

        // Solo agregamos una cabecera reconocible para que las pruebas
        // puedan comprobar que los bytes pasaron por el cifrador.
        let mut resultado = b"FAKE-CIFRADO:".to_vec();
        resultado.extend_from_slice(contenido);

        Ok(resultado)
    }

    fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifradoLibro> {
        if frase != self.frase {
            return Err(ErrorCifradoLibro::FraseIncorrectaOContenidoDanado);
        }

        let prefijo = b"FAKE-CIFRADO:";

        let Some(contenido) = contenido.strip_prefix(prefijo) else {
            return Err(ErrorCifradoLibro::ArchivoInvalido);
        };

        Ok(contenido.to_vec())
    }
}
