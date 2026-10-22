use super::{CategoriaCreada, ErrorCategoria, TipoMovimiento};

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

/// Categoría que clasifica movimientos (RF-MOV-02). Cada categoría es de un
/// solo tipo (ingreso o gasto); un movimiento solo puede usar una categoría
/// de su mismo tipo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Categoria {
    id: IdCategoria,
    nombre: String,
    tipo: TipoMovimiento,
}

impl Categoria {
    /// Valida y crea la categoría. Los nombres repetidos dentro del mismo
    /// tipo los revisa el caso de uso, con `tiene_nombre`.
    pub fn crear(
        id: IdCategoria,
        nombre: &str,
        tipo: TipoMovimiento,
    ) -> Result<Categoria, ErrorCategoria> {
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err(ErrorCategoria::NombreVacio);
        }

        Ok(Categoria {
            id,
            nombre: nombre.to_string(),
            tipo,
        })
    }

    /// Reconstruye la categoría desde su evento.
    pub fn desde_evento(evento: &CategoriaCreada) -> Categoria {
        Categoria {
            id: IdCategoria::nuevo(&evento.categoria_id),
            nombre: evento.nombre.clone(),
            tipo: evento.tipo,
        }
    }

    pub fn evento_creacion(&self) -> CategoriaCreada {
        CategoriaCreada {
            categoria_id: self.id.valor().to_string(),
            nombre: self.nombre.clone(),
            tipo: self.tipo,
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

    /// Compara sin distinguir mayúsculas ni espacios alrededor.
    pub fn tiene_nombre(&self, nombre: &str) -> bool {
        self.nombre.to_lowercase() == nombre.trim().to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crear(nombre: &str, tipo: TipoMovimiento) -> Result<Categoria, ErrorCategoria> {
        Categoria::crear(IdCategoria::nuevo("cat-1"), nombre, tipo)
    }

    #[test]
    fn crea_una_categoria_valida() {
        let categoria = crear("  Sueldo  ", TipoMovimiento::Ingreso).unwrap();

        assert_eq!(categoria.id().valor(), "cat-1");
        assert_eq!(categoria.nombre(), "Sueldo");
        assert_eq!(categoria.tipo(), TipoMovimiento::Ingreso);
    }

    #[test]
    fn rechaza_un_nombre_vacio() {
        for nombre in ["", "   "] {
            let error = crear(nombre, TipoMovimiento::Gasto).unwrap_err();

            assert_eq!(error, ErrorCategoria::NombreVacio);
            assert_eq!(error.campo(), "nombre");
        }
    }

    #[test]
    fn tiene_nombre_no_distingue_mayusculas() {
        let categoria = crear("Comida", TipoMovimiento::Gasto).unwrap();

        assert!(categoria.tiene_nombre("comida"));
        assert!(categoria.tiene_nombre("  COMIDA  "));
        assert!(!categoria.tiene_nombre("Transporte"));
    }

    #[test]
    fn el_evento_reconstruye_la_misma_categoria() {
        let categoria = crear("Sueldo", TipoMovimiento::Ingreso).unwrap();

        let evento = categoria.evento_creacion();
        let reconstruida = Categoria::desde_evento(&evento);

        assert_eq!(reconstruida, categoria);
    }
}
