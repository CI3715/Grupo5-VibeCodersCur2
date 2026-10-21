use serde::{Deserialize, Serialize};

/// Tipo de movimiento y de categoria. Viaja como "ingreso" o "gasto".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoMovimiento {
    Ingreso,
    Gasto,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn en_json_viaja_como_ingreso_o_gasto() {
        assert_eq!(
            serde_json::to_string(&TipoMovimiento::Ingreso).unwrap(),
            "\"ingreso\""
        );
        assert_eq!(
            serde_json::from_str::<TipoMovimiento>("\"gasto\"").unwrap(),
            TipoMovimiento::Gasto
        );
    }
}
