use crate::puertos::Reloj;

pub struct RelojFalso {
    momento: String,
}

impl RelojFalso {
    pub fn nuevo(momento: impl Into<String>) -> Self {
        Self {
            momento: momento.into(),
        }
    }
}

impl Reloj for RelojFalso {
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
