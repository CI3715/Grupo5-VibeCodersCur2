use serde::{Deserialize, Serialize};

use super::ErrorCategoria;

/// Tipo de un movimiento (y de la categoría que lo clasifica): ingreso o
/// gasto. Viaja como texto: "ingreso" o "gasto".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoMovimiento {
    Ingreso,
    Gasto,
}

impl TipoMovimiento {
    pub const TODOS: [TipoMovimiento; 2] = [TipoMovimiento::Ingreso, TipoMovimiento::Gasto];

    pub fn codigo(&self) -> &str {
        match self {
            TipoMovimiento::Ingreso => "ingreso",
            TipoMovimiento::Gasto => "gasto",
        }
    }

    pub fn desde_codigo(codigo: &str) -> Result<TipoMovimiento, ErrorCategoria> {
        TipoMovimiento::TODOS
            .into_iter()
            .find(|tipo| tipo.codigo() == codigo)
            .ok_or_else(|| ErrorCategoria::TipoDesconocido {
                codigo: codigo.to_string(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_tipo_se_lee_desde_su_codigo() {
        for tipo in TipoMovimiento::TODOS {
            assert_eq!(TipoMovimiento::desde_codigo(tipo.codigo()), Ok(tipo));
        }
    }

    #[test]
    fn rechaza_un_tipo_desconocido() {
        let error = TipoMovimiento::desde_codigo("transferencia").unwrap_err();

        assert_eq!(
            error,
            ErrorCategoria::TipoDesconocido {
                codigo: "transferencia".to_string()
            }
        );
        assert_eq!(error.campo(), "tipo");
    }

    #[test]
    fn en_json_viaja_con_el_mismo_codigo() {
        for tipo in TipoMovimiento::TODOS {
            let json = serde_json::to_string(&tipo).unwrap();

            assert_eq!(json, format!("\"{}\"", tipo.codigo()));
            assert_eq!(serde_json::from_str::<TipoMovimiento>(&json).unwrap(), tipo);
        }
    }
}
