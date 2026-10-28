use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::cambio::{ErrorMoneda, Moneda};

use super::monedas::monedas_disponibles;

#[derive(Debug)]
pub enum ErrorCrearMoneda<E> {
    Validacion(ErrorMoneda),
    Almacen(E),
}

impl<E> From<ErrorMoneda> for ErrorCrearMoneda<E> {
    fn from(error: ErrorMoneda) -> Self {
        Self::Validacion(error)
    }
}

pub struct SolicitudCrearMoneda {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
}

/// Crea una moneda propia y guarda su evento MonedaCreada.
pub struct CrearMoneda<'a, A, R, G, D>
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

impl<'a, A, R, G, D> CrearMoneda<'a, A, R, G, D>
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

    /// El codigo no puede repetir el de otra moneda, tampoco el de una de
    /// fabrica: asi nadie puede redefinirlas.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudCrearMoneda,
    ) -> Result<Moneda, ErrorCrearMoneda<A::Error>> {
        let moneda = Moneda::nueva(
            &solicitud.codigo,
            &solicitud.nombre,
            &solicitud.simbolo,
            solicitud.decimales,
        )?;

        let eventos = self.almacen.listar().map_err(ErrorCrearMoneda::Almacen)?;
        if monedas_disponibles(&eventos)
            .iter()
            .any(|existente| existente.codigo() == moneda.codigo())
        {
            return Err(ErrorCrearMoneda::Validacion(ErrorMoneda::CodigoRepetido {
                codigo: moneda.codigo().to_string(),
            }));
        }

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::MonedaCreada(moneda.evento_creacion()),
        };
        self.almacen
            .guardar(evento)
            .map_err(ErrorCrearMoneda::Almacen)?;

        Ok(moneda)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    fn solicitud(
        codigo: &str,
        nombre: &str,
        simbolo: &str,
        decimales: u32,
    ) -> SolicitudCrearMoneda {
        SolicitudCrearMoneda {
            codigo: codigo.to_string(),
            nombre: nombre.to_string(),
            simbolo: simbolo.to_string(),
            decimales,
        }
    }

    fn crear(
        almacen: &mut AlmacenEventosMemoria,
        datos: SolicitudCrearMoneda,
    ) -> Result<Moneda, ErrorCrearMoneda<<AlmacenEventosMemoria as AlmacenEventos>::Error>> {
        let reloj = RelojFalso::nuevo("2026-10-28T12:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec!["evento-001".to_string()]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        CrearMoneda::nuevo(almacen, &reloj, &ids, &dispositivo).ejecutar(datos)
    }

    fn error_de_validacion(
        resultado: Result<Moneda, ErrorCrearMoneda<impl std::fmt::Debug>>,
    ) -> ErrorMoneda {
        match resultado {
            Err(ErrorCrearMoneda::Validacion(error)) => error,
            otro => panic!("se esperaba un error de validacion: {otro:?}"),
        }
    }

    #[test]
    fn crea_una_moneda_y_guarda_su_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let moneda = crear(&mut almacen, solicitud("cop", "Peso colombiano", "$", 2)).unwrap();

        assert_eq!(moneda.codigo(), "COP");
        let eventos = almacen.listar().unwrap();
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].id, "evento-001");
        assert_eq!(eventos[0].momento, "2026-10-28T12:00:00Z");
        assert_eq!(eventos[0].dispositivo_origen, "dispositivo-test");
        assert_eq!(
            eventos[0].datos,
            DatosEvento::MonedaCreada(moneda.evento_creacion())
        );
    }

    #[test]
    fn rechaza_cada_dato_invalido_sin_guardar_nada() {
        let casos = [
            (solicitud("CO", "Peso", "$", 2), "codigo"),
            (solicitud("COP1", "Peso", "$", 2), "codigo"),
            (solicitud("COP", " ", "$", 2), "nombre"),
            (solicitud("COP", "Peso", "", 2), "simbolo"),
            (solicitud("COP", "Peso", "$", 9), "decimales"),
        ];

        for (datos, campo) in casos {
            let mut almacen = AlmacenEventosMemoria::nuevo();

            let error = error_de_validacion(crear(&mut almacen, datos));

            assert_eq!(error.campo(), campo);
            assert!(almacen.listar().unwrap().is_empty());
        }
    }

    #[test]
    fn no_permite_redefinir_una_moneda_de_fabrica() {
        for codigo in ["VES", " usd ", "Eur", "USDT"] {
            let mut almacen = AlmacenEventosMemoria::nuevo();

            let error = error_de_validacion(crear(&mut almacen, solicitud(codigo, "Otra", "?", 4)));

            assert_eq!(
                error,
                ErrorMoneda::CodigoRepetido {
                    codigo: codigo.trim().to_uppercase()
                }
            );
            assert_eq!(error.campo(), "codigo");
            assert!(almacen.listar().unwrap().is_empty());
        }
    }

    #[test]
    fn rechaza_el_codigo_de_una_moneda_propia_ya_creada() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        crear(&mut almacen, solicitud("COP", "Peso colombiano", "$", 2)).unwrap();

        let error = error_de_validacion(crear(&mut almacen, solicitud("cop", "Otro", "?", 0)));

        assert_eq!(
            error,
            ErrorMoneda::CodigoRepetido {
                codigo: "COP".to_string()
            }
        );
        assert_eq!(almacen.listar().unwrap().len(), 1);
    }
}
