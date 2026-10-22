use crate::puertos::{AlmacenEventos, DatosEvento};

use dominio::libro::Categoria;

use super::categorias::{categorias_de_fabrica, codigo_tipo};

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

        let mut categorias = categorias_de_fabrica();

        // Reconstruye las categorías personalizadas
        // almacenadas como eventos CategoriaCreada.
        categorias.extend(eventos.iter().filter_map(|evento| match &evento.datos {
            DatosEvento::CategoriaCreada(datos) => Some(Categoria::desde_evento(datos)),

            _ => None,
        }));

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
