use serde::{Deserialize, Serialize};

use super::TipoCuenta;

/// Evento de creacion de una cuenta. Se guarda como JSON y nunca se modifica:
/// si se agregan campos, deben tener valor por defecto para leer eventos viejos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuentaCreada {
    pub cuenta_id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    /// Codigo de la moneda ("USD").
    pub moneda: String,
    /// Texto con los decimales de la moneda ("10.00").
    pub saldo_inicial: String,
}

impl CuentaCreada {
    /// Valor de la columna `tipo` en el almacen de eventos.
    pub const TIPO: &str = "CuentaCreada";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_guarda_con_esta_forma_en_json() {
        let evento = CuentaCreada {
            cuenta_id: "c-1".to_string(),
            nombre: "Banesco".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: "VES".to_string(),
            saldo_inicial: "1250.50".to_string(),
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "cuenta_id": "c-1",
                "nombre": "Banesco",
                "tipo": "banco",
                "moneda": "VES",
                "saldo_inicial": "1250.50"
            })
        );
        assert_eq!(
            serde_json::from_value::<CuentaCreada>(json).unwrap(),
            evento
        );
    }
}
