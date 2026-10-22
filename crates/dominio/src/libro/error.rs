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

/// Errores al crear una categoría. `campo()` dice qué campo del formulario falla.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCategoria {
    #[error("El nombre de la categoría no puede estar vacío.")]
    NombreVacio,
    #[error("«{codigo}» no es un tipo de movimiento válido.")]
    TipoDesconocido { codigo: String },
}

impl ErrorCategoria {
    pub fn campo(&self) -> &str {
        match self {
            ErrorCategoria::NombreVacio => "nombre",
            ErrorCategoria::TipoDesconocido { .. } => "tipo",
        }
    }
}

/// Errores al registrar o corregir un movimiento. `campo()` dice qué campo
/// del formulario falla.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorMovimiento {
    #[error("{0}")]
    MontoInvalido(#[source] ErrorMonto),
    #[error("El monto debe ser mayor que cero.")]
    MontoNoPositivo,
    #[error("La fecha no puede ser futura.")]
    FechaFutura,
    #[error(
        "La categoría «{nombre}» es de tipo {tipo_categoria}, pero el movimiento es de tipo {tipo_movimiento}."
    )]
    CategoriaTipoIncorrecto {
        nombre: String,
        tipo_categoria: String,
        tipo_movimiento: String,
    },
    #[error("Un ajuste no se puede volver a corregir.")]
    NoSePuedeCorregirUnAjuste,
}

impl ErrorMovimiento {
    pub fn campo(&self) -> &str {
        match self {
            ErrorMovimiento::MontoInvalido(_) | ErrorMovimiento::MontoNoPositivo => "monto",
            ErrorMovimiento::FechaFutura => "fecha",
            ErrorMovimiento::CategoriaTipoIncorrecto { .. } => "categoria_id",
            ErrorMovimiento::NoSePuedeCorregirUnAjuste => "movimiento_id",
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

    #[test]
    fn cada_error_de_categoria_indica_su_campo() {
        let casos = [
            (ErrorCategoria::NombreVacio, "nombre"),
            (
                ErrorCategoria::TipoDesconocido {
                    codigo: "x".to_string(),
                },
                "tipo",
            ),
        ];

        for (error, campo) in casos {
            assert_eq!(error.campo(), campo, "{error:?}");
        }
    }

    #[test]
    fn cada_error_de_movimiento_indica_su_campo() {
        let casos = [
            (
                ErrorMovimiento::MontoInvalido(ErrorMonto::Desbordamiento),
                "monto",
            ),
            (ErrorMovimiento::MontoNoPositivo, "monto"),
            (ErrorMovimiento::FechaFutura, "fecha"),
            (
                ErrorMovimiento::CategoriaTipoIncorrecto {
                    nombre: "Sueldo".to_string(),
                    tipo_categoria: "ingreso".to_string(),
                    tipo_movimiento: "gasto".to_string(),
                },
                "categoria_id",
            ),
            (ErrorMovimiento::NoSePuedeCorregirUnAjuste, "movimiento_id"),
        ];

        for (error, campo) in casos {
            assert_eq!(error.campo(), campo, "{error:?}");
        }
    }
}
