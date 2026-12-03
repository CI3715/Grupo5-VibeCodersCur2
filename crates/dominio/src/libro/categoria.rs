use super::{CategoriaCreada, TipoMovimiento};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdCategoria(String);

impl IdCategoria {
    pub fn nuevo(valor: &str) -> IdCategoria {
        IdCategoria(valor.to_string())
    }

    pub fn valor(&self) -> &str {
        &self.0
    }
}

/// Categoria de ingresos o de gastos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    id: IdCategoria,
    nombre: String,
    tipo: TipoMovimiento,
}

impl Categoria {
    pub fn nueva(id: IdCategoria, nombre: &str, tipo: TipoMovimiento) -> Categoria {
        Categoria {
            id,
            nombre: nombre.trim().to_string(),
            tipo,
        }
    }

    pub fn desde_evento(evento: &CategoriaCreada) -> Categoria {
        Categoria::nueva(
            IdCategoria::nuevo(&evento.categoria_id),
            &evento.nombre,
            evento.tipo,
        )
    }

    pub fn evento_creacion(&self) -> CategoriaCreada {
        CategoriaCreada {
            categoria_id: self.id.valor().to_string(),
            nombre: self.nombre.clone(),
            tipo: self.tipo,
            padre_id: None,
        }
    }

    pub fn id(&self) -> &IdCategoria {
        &self.id
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    pub fn tipo(&self) -> TipoMovimiento {
        self.tipo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_evento_reconstruye_la_misma_categoria() {
        let categoria = Categoria::nueva(
            IdCategoria::nuevo("cat-1"),
            " Comida ",
            TipoMovimiento::Gasto,
        );

        let evento = categoria.evento_creacion();

        assert_eq!(categoria.nombre(), "Comida");
        assert_eq!(Categoria::desde_evento(&evento), categoria);
    }

    #[test]
    fn el_evento_se_guarda_con_esta_forma_en_json() {
        let evento = Categoria::nueva(
            IdCategoria::nuevo("cat-1"),
            "Sueldo",
            TipoMovimiento::Ingreso,
        )
        .evento_creacion();

        assert_eq!(
            serde_json::to_value(&evento).unwrap(),
            serde_json::json!({
                "categoria_id": "cat-1",
                "nombre": "Sueldo",
                "tipo": "ingreso"
            })
        );
    }
}
