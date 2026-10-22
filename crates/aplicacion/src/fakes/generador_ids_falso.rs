use std::cell::RefCell;
use std::collections::VecDeque;

use crate::puertos::GeneradorIds;

/// Implementación controlada de GeneradorIds para pruebas.
///
/// Devuelve los identificadores en el mismo orden
/// en que fueron configurados.
pub struct GeneradorIdsFalso {
    ids: RefCell<VecDeque<String>>,
}

impl GeneradorIdsFalso {
    /// Crea el generador con una secuencia predefinida de IDs.
    pub fn nuevo(ids: Vec<String>) -> Self {
        Self {
            ids: RefCell::new(ids.into()),
        }
    }
}

impl GeneradorIds for GeneradorIdsFalso {
    /// Devuelve y consume el siguiente identificador configurado.
    ///
    /// Si no quedan identificadores, la prueba falla para indicar
    /// que el fake no fue preparado correctamente.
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
