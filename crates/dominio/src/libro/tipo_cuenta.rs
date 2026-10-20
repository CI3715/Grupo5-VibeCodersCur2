use serde::{Deserialize, Serialize};

use super::ErrorCuenta;

/// Tipo de cuenta (RF-LIB-01). Viaja como texto: "efectivo", "banco",
/// "billetera" (billetera digital) o "tarjeta".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoCuenta {
    Efectivo,
    Banco,
    Billetera,
    Tarjeta,
}

impl TipoCuenta {
    pub const TODOS: [TipoCuenta; 4] = [
        TipoCuenta::Efectivo,
        TipoCuenta::Banco,
        TipoCuenta::Billetera,
        TipoCuenta::Tarjeta,
    ];

    pub fn codigo(&self) -> &str {
        match self {
            TipoCuenta::Efectivo => "efectivo",
            TipoCuenta::Banco => "banco",
            TipoCuenta::Billetera => "billetera",
            TipoCuenta::Tarjeta => "tarjeta",
        }
    }

    pub fn desde_codigo(codigo: &str) -> Result<TipoCuenta, ErrorCuenta> {
        TipoCuenta::TODOS
            .into_iter()
            .find(|tipo| tipo.codigo() == codigo)
            .ok_or_else(|| ErrorCuenta::TipoDesconocido {
                codigo: codigo.to_string(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_tipo_se_lee_desde_su_codigo() {
        for tipo in TipoCuenta::TODOS {
            assert_eq!(TipoCuenta::desde_codigo(tipo.codigo()), Ok(tipo));
        }
    }

    #[test]
    fn rechaza_un_tipo_desconocido() {
        let error = TipoCuenta::desde_codigo("cripto").unwrap_err();

        assert_eq!(
            error,
            ErrorCuenta::TipoDesconocido {
                codigo: "cripto".to_string()
            }
        );
        assert_eq!(error.campo(), "tipo");
    }

    #[test]
    fn en_json_viaja_con_el_mismo_codigo() {
        for tipo in TipoCuenta::TODOS {
            let json = serde_json::to_string(&tipo).unwrap();

            assert_eq!(json, format!("\"{}\"", tipo.codigo()));
            assert_eq!(serde_json::from_str::<TipoCuenta>(&json).unwrap(), tipo);
        }
    }
}
