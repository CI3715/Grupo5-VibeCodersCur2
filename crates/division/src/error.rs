use std::fmt;

/// Error 400 de la division: `{ codigo, mensaje, campo }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorDivision {
    codigo: &'static str,
    campo: &'static str,
    mensaje: String,
}

impl ErrorDivision {
    pub(crate) fn en_monto(codigo: &'static str, mensaje: impl Into<String>) -> Self {
        Self {
            codigo,
            campo: "monto",
            mensaje: mensaje.into(),
        }
    }

    pub(crate) fn en_regla(codigo: &'static str, mensaje: impl Into<String>) -> Self {
        Self {
            codigo,
            campo: "regla",
            mensaje: mensaje.into(),
        }
    }

    pub fn codigo(&self) -> &str {
        self.codigo
    }

    pub fn campo(&self) -> &str {
        self.campo
    }

    pub fn mensaje(&self) -> &str {
        &self.mensaje
    }
}

impl fmt::Display for ErrorDivision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.mensaje)
    }
}

impl std::error::Error for ErrorDivision {}
