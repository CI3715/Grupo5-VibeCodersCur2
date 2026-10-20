use crate::puertos::IdentificadorDispositivo;

pub struct IdentificadorDispositivoFalso {
    id: String,
}

impl IdentificadorDispositivoFalso {
    pub fn nuevo(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }
}

impl IdentificadorDispositivo for IdentificadorDispositivoFalso {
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
