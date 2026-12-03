use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::CategoriaArchivada;

use super::proyeccion_categorias::proyectar_categorias;

#[derive(Debug)]
pub enum ErrorArchivarCategoria<E> {
    CategoriaNoExiste,
    CategoriaEliminada,
    Almacen(E),
}

impl<E> ErrorArchivarCategoria<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::CategoriaNoExiste | Self::CategoriaEliminada => Some("id"),
            Self::Almacen(_) => None,
        }
    }
}

pub struct ArchivarCategoria<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    almacen: &'a mut A,
    reloj: &'a R,
    generador_ids: &'a G,
    dispositivo: &'a D,
}

impl<'a, A, R, G, D> ArchivarCategoria<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    pub fn nuevo(
        almacen: &'a mut A,
        reloj: &'a R,
        generador_ids: &'a G,
        dispositivo: &'a D,
    ) -> Self {
        Self {
            almacen,
            reloj,
            generador_ids,
            dispositivo,
        }
    }

    pub fn ejecutar(&mut self, categoria_id: &str) -> Result<(), ErrorArchivarCategoria<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorArchivarCategoria::Almacen)?;

        let categorias = proyectar_categorias(&eventos);

        let categoria = categorias
            .iter()
            .find(|c| c.id == categoria_id)
            .ok_or(ErrorArchivarCategoria::CategoriaNoExiste)?;

        if categoria.eliminada {
            return Err(ErrorArchivarCategoria::CategoriaEliminada);
        }

        // Archivar dos veces no genera eventos adicionales.
        if categoria.archivada {
            return Ok(());
        }

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::CategoriaArchivada(CategoriaArchivada {
                categoria_id: categoria_id.to_string(),
            }),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorArchivarCategoria::Almacen)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };
    use dominio::libro::{CategoriaCreada, TipoMovimiento};

    #[test]
    fn archivar_padre_archiva_hijos_y_es_idempotente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(EventoLibro {
                id: "evento-mercado".to_string(),
                momento: "2026-12-01T10:00:00Z".to_string(),
                dispositivo_origen: "laptop".to_string(),
                datos: DatosEvento::CategoriaCreada(CategoriaCreada {
                    categoria_id: "cat-mercado".to_string(),
                    nombre: "Mercado".to_string(),
                    tipo: TipoMovimiento::Gasto,
                    padre_id: Some("cat-alimentacion".to_string()),
                }),
            })
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec!["evento-archivo".to_string()]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let mut caso = ArchivarCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

        caso.ejecutar("cat-alimentacion").unwrap();

        // Un segundo archivado no genera otro evento.
        caso.ejecutar("cat-alimentacion").unwrap();

        let eventos = almacen.listar().unwrap();
        assert_eq!(eventos.len(), 2);

        let categorias = proyectar_categorias(&eventos);

        let padre = categorias
            .iter()
            .find(|c| c.id == "cat-alimentacion")
            .unwrap();

        let hijo = categorias.iter().find(|c| c.id == "cat-mercado").unwrap();

        assert!(padre.archivada);
        assert!(hijo.archivada);
    }
}
