use std::cell::RefCell;
use std::collections::VecDeque;

use crate::puertos::GeneradorIds;

pub struct GeneradorIdsFalso {
    ids: RefCell<VecDeque<String>>,
}

impl GeneradorIdsFalso {
    pub fn nuevo(ids: Vec<String>) -> Self {
        Self {
            ids: RefCell::new(ids.into()),
        }
    }
}

impl GeneradorIds for GeneradorIdsFalso {
    fn generar(&self) -> String {
        self.ids
            .borrow_mut()
            .pop_front()
            .expect("No quedan identificadores configurados en GeneradorIdsFalso")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puertos::GeneradorIds;

    #[test]
    fn devuelve_los_identificadores_en_el_orden_configurado() {
        let generador =
            GeneradorIdsFalso::nuevo(vec!["cuenta-001".to_string(), "evento-001".to_string()]);

        assert_eq!(generador.generar(), "cuenta-001");
        assert_eq!(generador.generar(), "evento-001");
    }
}
