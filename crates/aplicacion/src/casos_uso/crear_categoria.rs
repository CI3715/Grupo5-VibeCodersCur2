use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::{Categoria, IdCategoria};

use super::categorias::{categorias_de_fabrica, tipo_desde_codigo};

/// Datos necesarios para crear una categoría personalizada.
pub struct SolicitudCrearCategoria {
    pub nombre: String,
    pub tipo: String,
}

/// Errores que puede producir el caso de uso CrearCategoria.
#[derive(Debug)]
pub enum ErrorCrearCategoria<E> {
    NombreVacio,
    NombreRepetido { nombre: String },
    TipoDesconocido { tipo: String },
    Almacen(E),
}

impl<E> ErrorCrearCategoria<E> {
    /// Indica qué campo del formulario produjo el error.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::NombreVacio | Self::NombreRepetido { .. } => Some("nombre"),

            Self::TipoDesconocido { .. } => Some("tipo"),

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

        let tipo = tipo_desde_codigo(&solicitud.tipo).ok_or_else(|| {
            ErrorCrearCategoria::TipoDesconocido {
                tipo: solicitud.tipo.clone(),
            }
        })?;

        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorCrearCategoria::Almacen)?;

        // Se consideran tanto las categorías de fábrica como
        // las categorías personalizadas ya creadas.
        let repetida_de_fabrica = categorias_de_fabrica().iter().any(|categoria| {
            categoria.tipo() == tipo && categoria.nombre().to_lowercase() == nombre.to_lowercase()
        });

        let repetida_personalizada = eventos.iter().any(|evento| match &evento.datos {
            DatosEvento::CategoriaCreada(datos) => {
                datos.tipo == tipo && datos.nombre.to_lowercase() == nombre.to_lowercase()
            }

            _ => false,
        });

        if repetida_de_fabrica || repetida_personalizada {
            return Err(ErrorCrearCategoria::NombreRepetido {
                nombre: nombre.to_string(),
            });
        }

        let categoria = Categoria::nueva(
            IdCategoria::nuevo(&self.generador_ids.generar()),
            nombre,
            tipo,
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
            })
            .unwrap();
        }

        let error = {
            let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCrearCategoria {
                nombre: "MASCOTAS".to_string(),
                tipo: "gasto".to_string(),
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
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("nombre"));
    }
}
