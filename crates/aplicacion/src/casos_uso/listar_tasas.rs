use std::collections::HashSet;

use crate::puertos::{AlmacenEventos, DatosEvento};

/// Una tasa individual dentro del historial de un par.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasaListada {
    pub id: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
}

/// Historial de tasas agrupado por par.
///
/// Ejemplo:
/// USD→VES
///   - 880.00
///   - 887.00
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistorialParTasas {
    pub par: String,
    pub historial: Vec<TasaListada>,
}

/// Error producido al consultar las tasas.
#[derive(Debug)]
pub enum ErrorListarTasas<E> {
    Almacen(E),
}

/// Caso de uso que reconstruye el historial
/// de tasas activas agrupadas por par.
pub struct ListarTasas<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> ListarTasas<'a, A>
where
    A: AlmacenEventos,
{
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    pub fn ejecutar(&self) -> Result<Vec<HistorialParTasas>, ErrorListarTasas<A::Error>> {
        let eventos = self.almacen.listar().map_err(ErrorListarTasas::Almacen)?;

        // Primero obtenemos los IDs que fueron
        // eliminados mediante TasaEliminada.
        let eliminadas: HashSet<String> = eventos
            .iter()
            .filter_map(|evento| match &evento.datos {
                DatosEvento::TasaEliminada(datos) => Some(datos.tasa_id.clone()),

                _ => None,
            })
            .collect();

        let mut resultado: Vec<HistorialParTasas> = Vec::new();

        // Recorremos en el mismo orden del libro.
        // Esto conserva el orden de registro de
        // las tasas dentro del historial.
        for evento in &eventos {
            let DatosEvento::TasaRegistrada(datos) = &evento.datos else {
                continue;
            };

            // Una tasa eliminada permanece en el libro,
            // pero deja de aparecer entre las disponibles.
            if eliminadas.contains(&datos.tasa_id) {
                continue;
            }

            let par = format!("{}→{}", datos.origen, datos.destino);

            let tasa = TasaListada {
                id: datos.tasa_id.clone(),
                valor: datos.valor.clone(),
                fecha: datos.fecha.clone(),
                fuente: datos.fuente.clone(),
            };

            // Si el par ya apareció antes, agregamos
            // la tasa a su historial.
            if let Some(grupo) = resultado.iter_mut().find(|grupo| grupo.par == par) {
                grupo.historial.push(tasa);
            } else {
                // Primer registro encontrado para este par.
                resultado.push(HistorialParTasas {
                    par,
                    historial: vec![tasa],
                });
            }
        }

        Ok(resultado)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::AlmacenEventosMemoria;

    use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};

    use dominio::libro::{TasaEliminada, TasaRegistrada};

    fn evento_tasa(
        evento_id: &str,
        tasa_id: &str,
        origen: &str,
        destino: &str,
        valor: &str,
        fecha: &str,
    ) -> EventoLibro {
        EventoLibro {
            id: evento_id.to_string(),
            momento: "2026-10-28T10:00:00Z".to_string(),
            dispositivo_origen: "test".to_string(),

            datos: DatosEvento::TasaRegistrada(TasaRegistrada {
                tasa_id: tasa_id.to_string(),
                origen: origen.to_string(),
                destino: destino.to_string(),
                valor: valor.to_string(),
                fecha: fecha.to_string(),
                fuente: "BCV".to_string(),
            }),
        }
    }

    #[test]
    fn agrupa_las_tasas_por_par() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento_tasa("e-1", "t-1", "USD", "VES", "880", "2026-10-20"))
            .unwrap();

        almacen
            .guardar(evento_tasa("e-2", "t-2", "USD", "VES", "887", "2026-10-23"))
            .unwrap();

        almacen
            .guardar(evento_tasa(
                "e-3",
                "t-3",
                "EUR",
                "USD",
                "1.16",
                "2026-10-23",
            ))
            .unwrap();

        let resultado = ListarTasas::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(resultado.len(), 2);

        assert_eq!(resultado[0].par, "USD→VES");

        assert_eq!(resultado[0].historial.len(), 2);

        assert_eq!(resultado[1].par, "EUR→USD");
    }

    #[test]
    fn no_muestra_una_tasa_eliminada() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento_tasa("e-1", "t-1", "USD", "VES", "880", "2026-10-20"))
            .unwrap();

        almacen
            .guardar(evento_tasa("e-2", "t-2", "USD", "VES", "887", "2026-10-23"))
            .unwrap();

        almacen
            .guardar(EventoLibro {
                id: "e-3".to_string(),
                momento: "2026-10-28T10:00:00Z".to_string(),
                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::TasaEliminada(TasaEliminada {
                    tasa_id: "t-1".to_string(),
                }),
            })
            .unwrap();

        let resultado = ListarTasas::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(resultado.len(), 1);

        assert_eq!(resultado[0].historial.len(), 1);

        assert_eq!(resultado[0].historial[0].id, "t-2");
    }
}
