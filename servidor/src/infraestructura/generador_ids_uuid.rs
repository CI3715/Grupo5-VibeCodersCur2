use uuid::Uuid;

use crate::aplicacion::puertos::GeneradorIds;

/// Identificadores reales del servidor: UUID v4 aleatorios.
pub struct GeneradorIdsUuid;

impl GeneradorIds for GeneradorIdsUuid {
    fn generar(&self) -> String {
        Uuid::new_v4().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genera_uuid_distintos() {
        let a = GeneradorIdsUuid.generar();
        let b = GeneradorIdsUuid.generar();

        assert_ne!(a, b);
        assert!(Uuid::parse_str(&a).is_ok());
    }
}
