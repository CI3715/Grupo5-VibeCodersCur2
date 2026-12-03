use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::{Categoria, IdCategoria};

use super::categorias::tipo_desde_codigo;
use super::proyeccion_categorias::{normalizar_nombre, proyectar_categorias};

/// Datos necesarios para crear una categoría personalizada.
pub struct SolicitudCrearCategoria {
    pub nombre: String,
    pub tipo: String,
    pub padre_id: Option<String>,
}

/// Errores que puede producir el caso de uso CrearCategoria.
#[derive(Debug)]
pub enum ErrorCrearCategoria<E> {
    NombreVacio,
    NombreRepetido { nombre: String },
    TipoDesconocido { tipo: String },
    PadreNoExiste,
    PadreNoDisponible,
    TercerNivel,
    TipoDistintoAlPadre,
    Almacen(E),
}

impl<E> ErrorCrearCategoria<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::NombreVacio | Self::NombreRepetido { .. } => Some("nombre"),

            Self::TipoDesconocido { .. } | Self::TipoDistintoAlPadre => Some("tipo"),

            Self::PadreNoExiste | Self::PadreNoDisponible | Self::TercerNivel => Some("padre_id"),

            Self::Almacen(_) => None,
        }
    }
}

/// Caso de uso encargado de registrar una categoría personalizada.
pub struct CrearCategoria<'a, A, R, G, D>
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

impl<'a, A, R, G, D> CrearCategoria<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    /// Construye el caso de uso con las dependencias necesarias.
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
    /// Valida la solicitud y registra CategoriaCreada
    /// en el libro de eventos.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudCrearCategoria,
    ) -> Result<Categoria, ErrorCrearCategoria<A::Error>> {
        let nombre = solicitud.nombre.trim();

        if nombre.is_empty() {
            return Err(ErrorCrearCategoria::NombreVacio);
        }

        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorCrearCategoria::Almacen)?;

        let categorias = proyectar_categorias(&eventos);

        let padre_id = solicitud.padre_id.as_ref().map(|id| id.trim().to_string());

        // El tipo es opcional solamente para subcategorías.
        let tipo_solicitado = if solicitud.tipo.trim().is_empty() {
            None
        } else {
            Some(tipo_desde_codigo(&solicitud.tipo).ok_or_else(|| {
                ErrorCrearCategoria::TipoDesconocido {
                    tipo: solicitud.tipo.clone(),
                }
            })?)
        };

        let tipo = match padre_id.as_deref() {
            Some(id_padre) => {
                let padre = categorias
                    .iter()
                    .find(|c| c.id == id_padre)
                    .ok_or(ErrorCrearCategoria::PadreNoExiste)?;

                if padre.archivada || padre.eliminada {
                    return Err(ErrorCrearCategoria::PadreNoDisponible);
                }

                // No permitimos subcategorías de subcategorías.
                if padre.padre_id.is_some() {
                    return Err(ErrorCrearCategoria::TercerNivel);
                }

                // Si el usuario indicó un tipo, debe coincidir.
                if let Some(tipo) = tipo_solicitado {
                    if tipo != padre.tipo {
                        return Err(ErrorCrearCategoria::TipoDistintoAlPadre);
                    }
                }

                // La subcategoría hereda el tipo.
                padre.tipo
            }

            None => tipo_solicitado.ok_or_else(|| ErrorCrearCategoria::TipoDesconocido {
                tipo: solicitud.tipo.clone(),
            })?,
        };

        // Comparamos nombres entre hermanas, no entre todas
        // las categorías del libro.
        let nombre_normalizado = normalizar_nombre(nombre);

        let repetida = categorias.iter().any(|categoria| {
            !categoria.archivada
                && !categoria.eliminada
                && categoria.padre_id == padre_id
                && normalizar_nombre(&categoria.nombre) == nombre_normalizado
        });

        if repetida {
            return Err(ErrorCrearCategoria::NombreRepetido {
                nombre: nombre.to_string(),
            });
        }

        let categoria = Categoria::nueva_con_padre(
            IdCategoria::nuevo(&self.generador_ids.generar()),
            nombre,
            tipo,
            padre_id,
        );

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::CategoriaCreada(categoria.evento_creacion()),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorCrearCategoria::Almacen)?;

        Ok(categoria)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };
    use crate::puertos::{AlmacenEventos, DatosEvento};

    #[test]
    fn crea_una_categoria_y_guarda_su_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-10-22T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![
            "cat-personal-1".to_string(),
            "evento-cat-1".to_string(),
        ]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let categoria = {
            let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCrearCategoria {
                nombre: "Mascotas".to_string(),
                tipo: "gasto".to_string(),
                padre_id: None,
            })
            .unwrap()
        };

        assert_eq!(categoria.id().valor(), "cat-personal-1");
        assert_eq!(categoria.nombre(), "Mascotas");

        let eventos = almacen.listar().unwrap();
        assert_eq!(eventos.len(), 1);

        let DatosEvento::CategoriaCreada(datos) = &eventos[0].datos else {
            panic!("se esperaba CategoriaCreada");
        };

        assert_eq!(datos.nombre, "Mascotas");
    }

    #[test]
    fn rechaza_categoria_repetida_del_mismo_tipo() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-10-22T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![
            "cat-1".to_string(),
            "evento-1".to_string(),
            "cat-2".to_string(),
        ]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        {
            let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCrearCategoria {
                nombre: "Mascotas".to_string(),
                tipo: "gasto".to_string(),
                padre_id: None,
            })
            .unwrap();
        }

        let error = {
            let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCrearCategoria {
                nombre: "MASCOTAS".to_string(),
                tipo: "gasto".to_string(),
                padre_id: None,
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("nombre"));
    }
    #[test]
    fn rechaza_nombre_vacio() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-22T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCrearCategoria {
                nombre: "   ".to_string(),
                tipo: "gasto".to_string(),
                padre_id: None,
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("nombre"));
    }
}
