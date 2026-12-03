use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::CategoriaRenombrada;

use super::proyeccion_categorias::{normalizar_nombre, proyectar_categorias};

#[derive(Debug)]
pub enum ErrorRenombrarCategoria<E> {
    CategoriaNoExiste,
    CategoriaEliminada,
    NombreVacio,
    NombreRepetido { nombre: String },
    Almacen(E),
}

impl<E> ErrorRenombrarCategoria<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::NombreVacio | Self::NombreRepetido { .. } => Some("nombre"),
            Self::CategoriaNoExiste | Self::CategoriaEliminada => Some("id"),
            Self::Almacen(_) => None,
        }
    }
}

pub struct RenombrarCategoria<'a, A, R, G, D>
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

impl<'a, A, R, G, D> RenombrarCategoria<'a, A, R, G, D>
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

    pub fn ejecutar(
        &mut self,
        categoria_id: &str,
        nombre: &str,
    ) -> Result<(), ErrorRenombrarCategoria<A::Error>> {
        let nombre = nombre.trim();

        if nombre.is_empty() {
            return Err(ErrorRenombrarCategoria::NombreVacio);
        }

        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorRenombrarCategoria::Almacen)?;

        let categorias = proyectar_categorias(&eventos);

        let categoria = categorias
            .iter()
            .find(|c| c.id == categoria_id)
            .ok_or(ErrorRenombrarCategoria::CategoriaNoExiste)?;

        if categoria.eliminada {
            return Err(ErrorRenombrarCategoria::CategoriaEliminada);
        }

        // Las hermanas activas no pueden compartir nombre.
        // Las archivadas no participan en esta validación.
        if !categoria.archivada {
            let nombre_normalizado = normalizar_nombre(nombre);

            let repetida = categorias.iter().any(|otra| {
                otra.id != categoria.id
                    && otra.padre_id == categoria.padre_id
                    && !otra.archivada
                    && !otra.eliminada
                    && normalizar_nombre(&otra.nombre) == nombre_normalizado
            });

            if repetida {
                return Err(ErrorRenombrarCategoria::NombreRepetido {
                    nombre: nombre.to_string(),
                });
            }
        }

        // Si el nombre no cambia, no generamos otro evento.
        if categoria.nombre == nombre {
            return Ok(());
        }

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::CategoriaRenombrada(CategoriaRenombrada {
                categoria_id: categoria_id.to_string(),
                nombre: nombre.to_string(),
            }),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorRenombrarCategoria::Almacen)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    #[test]
    fn renombra_sin_modificar_eventos_anteriores() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec!["evento-1".to_string()]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        RenombrarCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo)
            .ejecutar("cat-alimentacion", "Comida")
            .unwrap();

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);
        assert!(matches!(
            eventos[0].datos,
            DatosEvento::CategoriaRenombrada(_)
        ));

        let categorias = proyectar_categorias(&eventos);
        let categoria = categorias
            .iter()
            .find(|c| c.id == "cat-alimentacion")
            .unwrap();

        assert_eq!(categoria.nombre, "Comida");
    }
}
