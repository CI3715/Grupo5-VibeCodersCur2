use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCifrado {
    #[error("La frase de paso debe tener al menos {minimo} caracteres.")]
    FraseMuyCorta { minimo: usize },

    #[error("El archivo no es una copia cifrada de Cuentas Claras.")]
    ArchivoInvalido,

    #[error(
        "El archivo usa la versión {encontrada} del formato cifrado y la aplicación soporta la versión {soportada}."
    )]
    VersionNoSoportada { encontrada: u32, soportada: u32 },

    #[error("Frase de paso incorrecta o archivo dañado.")]
    FraseIncorrectaOArchivoDanado,
}
