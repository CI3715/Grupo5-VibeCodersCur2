use crate::puertos::AlmacenEventos;

use super::categorias::{categorias_disponibles, codigo_tipo};

/// Categoría preparada para ser consumida por la interfaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaListada {
    pub id: String,
    pub nombre: String,
    pub tipo: String,
}

/// Error producido al consultar las categorías.
#[derive(Debug)]
pub enum ErrorListarCategorias<E> {
    Almacen(E),
}

/// Caso de uso encargado de listar las categorías disponibles.
pub struct ListarCategorias<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> ListarCategorias<'a, A>
where
    A: AlmacenEventos,
{
    /// Construye el caso de uso usando el almacén del libro.
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    /// Devuelve las categorías de fábrica junto con
    /// las categorías personalizadas creadas por el usuario.
    pub fn ejecutar(&self) -> Result<Vec<CategoriaListada>, ErrorListarCategorias<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorListarCategorias::Almacen)?;

        // Las de fábrica más las personalizadas, reconstruidas
        // desde los eventos CategoriaCreada.
        let categorias = categorias_disponibles(&eventos);

        Ok(categorias
            .into_iter()
            .map(|categoria| CategoriaListada {
                id: categoria.id().valor().to_string(),
                nombre: categoria.nombre().to_string(),
                tipo: codigo_tipo(categoria.tipo()).to_string(),
            })
            .collect())
    }
}
