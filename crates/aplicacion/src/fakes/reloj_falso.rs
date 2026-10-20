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
}
