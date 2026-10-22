use crate::puertos::IdentificadorDispositivo;

/// Implementación de IdentificadorDispositivo utilizada en pruebas.
///
/// Siempre devuelve el mismo identificador para representar
/// un dispositivo estable y predecible.
pub struct IdentificadorDispositivoFalso {
    id: String,
}

impl IdentificadorDispositivoFalso {
    /// Crea el fake con el identificador que se devolverá
    /// durante toda la prueba.
    pub fn nuevo(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl IdentificadorDispositivo for IdentificadorDispositivoFalso {
    /// Devuelve siempre el identificador configurado.
    fn obtener(&self) -> String {
        self.id.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puertos::IdentificadorDispositivo;

    #[test]
    fn devuelve_siempre_el_mismo_identificador() {
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test-001");

        assert_eq!(dispositivo.obtener(), "dispositivo-test-001");

        assert_eq!(dispositivo.obtener(), "dispositivo-test-001");
    }
}
