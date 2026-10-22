use crate::puertos::Reloj;

/// Implementación controlada del puerto Reloj para pruebas.
///
/// Permite fijar un momento específico para que los tests
/// no dependan de la fecha y hora real del sistema.
pub struct RelojFalso {
    momento: String,
}

impl RelojFalso {
    /// Crea un reloj falso que siempre devolverá
    /// el momento indicado.
    pub fn nuevo(momento: impl Into<String>) -> Self {
        Self {
            momento: momento.into(),
        }
    }
}

impl Reloj for RelojFalso {
    /// Devuelve siempre el momento configurado.
    fn ahora(&self) -> String {
        self.momento.clone()
    }

    // Hoy es la fecha del momento configurado
    fn hoy(&self) -> String {
        self.momento.chars().take(10).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puertos::Reloj;

    #[test]
    fn devuelve_el_momento_configurado() {
        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

        assert_eq!(reloj.ahora(), "2026-10-18T12:00:00Z");
    }

    #[test]
    fn hoy_es_la_fecha_del_momento_configurado() {
        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

        assert_eq!(reloj.hoy(), "2026-10-18");
    }
}
