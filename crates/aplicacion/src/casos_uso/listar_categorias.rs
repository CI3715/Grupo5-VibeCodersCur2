use crate::puertos::AlmacenEventos;

use super::categorias::codigo_tipo;
use super::proyeccion_categorias::proyectar_categorias;

/// Categoría preparada para ser consumida por la interfaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaListada {
    pub id: String,
    pub nombre: String,
    pub tipo: String,
    pub padre_id: Option<String>,
    pub archivada: bool,
    pub duplicada: bool,
}

/// Error producido al consultar las categorías.
#[derive(Debug)]
pub enum ErrorListarCategorias<E> {
    Almacen(E),
}

/// Caso de uso encargado de listar las categorías del libro.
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
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    /// Conserva el comportamiento anterior:
    /// listar únicamente categorías disponibles.
    pub fn ejecutar(&self) -> Result<Vec<CategoriaListada>, ErrorListarCategorias<A::Error>> {
        self.ejecutar_con_archivadas(false)
    }

    /// Permite consultar también las categorías archivadas.
    pub fn ejecutar_con_archivadas(
        &self,
        incluir_archivadas: bool,
    ) -> Result<Vec<CategoriaListada>, ErrorListarCategorias<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorListarCategorias::Almacen)?;

        let categorias = proyectar_categorias(&eventos);

        Ok(categorias
            .into_iter()
            .filter(|categoria| {
                // Las eliminadas sin referencias desaparecen.
                // Si una eliminación quedó referenciada por un
                // movimiento sincronizado, se conserva como archivada.
                (!categoria.eliminada || categoria.archivada)
                    && (incluir_archivadas || !categoria.archivada)
            })
            .map(|categoria| CategoriaListada {
                id: categoria.id,
                nombre: categoria.nombre,
                tipo: codigo_tipo(categoria.tipo).to_string(),
                padre_id: categoria.padre_id,
                archivada: categoria.archivada,
                duplicada: categoria.duplicada,
            })
            .collect())
    }
}
