use crate::puertos::AlmacenEventos;

use super::monedas::monedas_disponibles;

/// Representación de una moneda preparada para ser
/// consumida por la interfaz de usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonedaDisponible {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
}

/// Lista las monedas de fabrica y las propias del usuario.
pub struct ListarMonedas<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> ListarMonedas<'a, A>
where
    A: AlmacenEventos,
{
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    pub fn ejecutar(&self) -> Result<Vec<MonedaDisponible>, A::Error> {
        let eventos = self.almacen.listar()?;

        Ok(monedas_disponibles(&eventos)
            .into_iter()
            .map(|moneda| MonedaDisponible {
                codigo: moneda.codigo().to_string(),
                nombre: moneda.nombre().to_string(),
                simbolo: moneda.simbolo().to_string(),
                decimales: moneda.decimales(),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::AlmacenEventosMemoria;

    #[test]
    fn devuelve_el_catalogo_de_fabrica() {
        let almacen = AlmacenEventosMemoria::nuevo();

        let monedas = ListarMonedas::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(monedas.len(), 4);

        assert_eq!(monedas[0].codigo, "VES");
        assert_eq!(monedas[1].codigo, "USD");
        assert_eq!(monedas[2].codigo, "EUR");
        assert_eq!(monedas[3].codigo, "USDT");

        assert!(monedas.iter().all(|moneda| moneda.decimales == 2));
    }

    #[test]
    fn incluye_las_propias_despues_de_las_de_fabrica() {
        use crate::puertos::{DatosEvento, EventoLibro};
        use dominio::cambio::Moneda;

        let mut almacen = AlmacenEventosMemoria::nuevo();
        let clp = Moneda::nueva("CLP", "Peso chileno", "$", 0).unwrap();
        almacen
            .guardar(EventoLibro {
                id: "e-1".to_string(),
                momento: "2026-10-28T12:00:00Z".to_string(),
                dispositivo_origen: "dispositivo-test".to_string(),
                datos: DatosEvento::MonedaCreada(clp.evento_creacion()),
            })
            .unwrap();

        let monedas = ListarMonedas::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(monedas.len(), 5);
        assert_eq!(
            monedas[4],
            MonedaDisponible {
                codigo: "CLP".to_string(),
                nombre: "Peso chileno".to_string(),
                simbolo: "$".to_string(),
                decimales: 0,
            }
        );
    }
}
