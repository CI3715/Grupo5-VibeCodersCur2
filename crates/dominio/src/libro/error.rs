use thiserror::Error;

use crate::cambio::ErrorMonto;

/// Errores al crear una cuenta. `campo()` dice que campo del formulario falla.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCuenta {
    #[error("El nombre de la cuenta no puede estar vacío.")]
    NombreVacio,
    #[error("Ya tienes una cuenta llamada «{nombre}». Elige otro nombre.")]
    NombreRepetido { nombre: String },
    #[error("«{codigo}» no es un tipo de cuenta válido.")]
    TipoDesconocido { codigo: String },
    #[error("La moneda «{codigo}» no está en el catálogo.")]
    MonedaDesconocida { codigo: String },
    #[error("{0}")]
    SaldoInicialInvalido(#[source] ErrorMonto),
    #[error("El saldo inicial no puede ser negativo.")]
    SaldoInicialNegativo,
}

impl ErrorCuenta {
    pub fn campo(&self) -> &str {
        match self {
            ErrorCuenta::NombreVacio | ErrorCuenta::NombreRepetido { .. } => "nombre",
            ErrorCuenta::TipoDesconocido { .. } => "tipo",
            ErrorCuenta::MonedaDesconocida { .. } => "moneda",
            ErrorCuenta::SaldoInicialInvalido(_) | ErrorCuenta::SaldoInicialNegativo => {
                "saldo_inicial"
            }
        }
    }
}

/// Errores al registrar un movimiento. `campo()` dice que campo falla.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorMovimiento {
    #[error("{0}")]
    MontoInvalido(#[source] ErrorMonto),
    #[error("El monto debe ser mayor que cero.")]
    MontoNoPositivo,
    #[error("«{texto}» no es una fecha válida.")]
    FechaInvalida { texto: String },
    #[error("La fecha no puede ser posterior a hoy.")]
    FechaFutura,
    #[error("La categoría «{categoria}» no corresponde a este tipo de movimiento.")]
    CategoriaDeOtroTipo { categoria: String },
    #[error("El monto corregido es igual al actual.")]
    MontoSinCambio,
}

impl ErrorMovimiento {
    pub fn campo(&self) -> &str {
        match self {
            ErrorMovimiento::MontoInvalido(_)
            | ErrorMovimiento::MontoNoPositivo
            | ErrorMovimiento::MontoSinCambio => "monto",
            ErrorMovimiento::FechaInvalida { .. } | ErrorMovimiento::FechaFutura => "fecha",
            ErrorMovimiento::CategoriaDeOtroTipo { .. } => "categoria",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_error_indica_su_campo() {
        let casos = [
            (ErrorCuenta::NombreVacio, "nombre"),
            (
                ErrorCuenta::NombreRepetido {
                    nombre: "Banco".to_string(),
                },
                "nombre",
            ),
            (
                ErrorCuenta::TipoDesconocido {
                    codigo: "x".to_string(),
                },
                "tipo",
            ),
            (
                ErrorCuenta::MonedaDesconocida {
                    codigo: "XYZ".to_string(),
                },
                "moneda",
            ),
            (
                ErrorCuenta::SaldoInicialInvalido(ErrorMonto::Desbordamiento),
                "saldo_inicial",
            ),
            (ErrorCuenta::SaldoInicialNegativo, "saldo_inicial"),
        ];

        for (error, campo) in casos {
            assert_eq!(error.campo(), campo, "{error:?}");
        }
    }

    #[test]
    fn el_error_de_saldo_usa_el_mensaje_del_monto() {
        let error = ErrorCuenta::SaldoInicialInvalido(ErrorMonto::Desbordamiento);

        assert_eq!(error.to_string(), "La cantidad es demasiado grande.");
    }
}
