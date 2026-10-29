use crate::puertos::AlmacenEventos;

use super::monedas::moneda_base_vigente;

/// Error producido al consultar la moneda base.
#[derive(Debug)]
pub enum ErrorObtenerMonedaBase<E> {
    /// Error proveniente del almacén de eventos.
    Almacen(E),
}

/// Caso de uso que devuelve la moneda base vigente.
///
/// Si nunca se ha cambiado, devuelve USD.
pub struct ObtenerMonedaBase<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> ObtenerMonedaBase<'a, A>
where
    A: AlmacenEventos,
{
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    /// Reconstruye la moneda base a partir de los
    /// eventos MonedaBaseCambiada.
    pub fn ejecutar(&self) -> Result<String, ErrorObtenerMonedaBase<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorObtenerMonedaBase::Almacen)?;

        Ok(moneda_base_vigente(&eventos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::AlmacenEventosMemoria;

    use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};

    use dominio::libro::MonedaBaseCambiada;

    #[test]
    fn devuelve_usd_si_nunca_se_cambio_la_base() {
        let almacen = AlmacenEventosMemoria::nuevo();

        let resultado = ObtenerMonedaBase::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(resultado, "USD");
    }

    #[test]
    fn devuelve_el_ultimo_cambio_registrado() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        for (id, codigo) in [("e-1", "EUR"), ("e-2", "VES")] {
            almacen
                .guardar(EventoLibro {
                    id: id.to_string(),
                    momento: "2026-10-28T10:00:00Z".to_string(),
                    dispositivo_origen: "test".to_string(),

                    datos: DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                        codigo: codigo.to_string(),
                    }),
                })
                .unwrap();
        }

        let resultado = ObtenerMonedaBase::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(resultado, "VES");
    }
}
