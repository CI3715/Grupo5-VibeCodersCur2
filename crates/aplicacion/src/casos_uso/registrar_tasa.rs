use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::cambio::{ErrorTasa, IdTasa, Tasa};

use dominio::libro::Fecha;

use super::monedas::monedas_disponibles;

/// Datos recibidos desde la interfaz para registrar una tasa.
///
/// El valor se recibe como texto para conservar precisión decimal
/// y evitar el uso de f32/f64.
pub struct SolicitudRegistrarTasa {
    pub origen: String,
    pub destino: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
}

/// Errores que puede producir RegistrarTasa.
#[derive(Debug)]
pub enum ErrorRegistrarTasa<E> {
    /// Error producido por las reglas de negocio de Tasa.
    Tasa(ErrorTasa),

    /// Indica un problema interno con la fecha entregada
    /// por la implementación del reloj.
    FechaActualInvalida { texto: String },

    /// Error producido por el almacén de eventos.
    Almacen(E),
}

impl<E> ErrorRegistrarTasa<E> {
    /// Devuelve el campo de la interfaz asociado al error.
    ///
    /// Los errores internos de reloj o almacenamiento no
    /// pertenecen a un campo introducido por el usuario.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::Tasa(error) => Some(error.campo()),

            Self::FechaActualInvalida { .. } | Self::Almacen(_) => None,
        }
    }
}

/// Caso de uso encargado de validar y registrar
/// una nueva tasa de cambio.
pub struct RegistrarTasa<'a, A, R, G, D>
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

impl<'a, A, R, G, D> RegistrarTasa<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    /// Construye el caso de uso con sus dependencias.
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

    /// Valida la tasa mediante dominio y registra
    /// TasaRegistrada en el libro de eventos.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudRegistrarTasa,
    ) -> Result<Tasa, ErrorRegistrarTasa<A::Error>> {
        // Recuperamos el libro porque el catálogo terminará
        // incluyendo también las monedas propias creadas.
        let eventos = self.almacen.listar().map_err(ErrorRegistrarTasa::Almacen)?;

        let catalogo = monedas_disponibles(&eventos);

        // Convertimos la fecha actual del reloj al tipo
        // utilizado por el dominio.
        let texto_hoy = self.reloj.hoy();

        let hoy = Fecha::desde_texto(&texto_hoy)
            .map_err(|_| ErrorRegistrarTasa::FechaActualInvalida { texto: texto_hoy })?;

        // El dominio se encarga de todas las reglas:
        // monedas válidas y distintas, valor positivo,
        // máximo 8 decimales, fecha y fuente.
        let tasa = Tasa::registrar(
            IdTasa::nuevo(&self.generador_ids.generar()),
            &catalogo,
            &solicitud.origen,
            &solicitud.destino,
            &solicitud.valor,
            &solicitud.fecha,
            &solicitud.fuente,
            hoy,
        )
        .map_err(ErrorRegistrarTasa::Tasa)?;

        // La tasa se persiste como un evento inmutable.
        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::TasaRegistrada(tasa.evento_registro()),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorRegistrarTasa::Almacen)?;

        Ok(tasa)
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
    fn registra_una_tasa_y_guarda_el_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador =
            GeneradorIdsFalso::nuevo(vec!["tasa-1".to_string(), "evento-tasa-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let tasa = {
            let mut caso = RegistrarTasa::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudRegistrarTasa {
                origen: "USD".to_string(),
                destino: "VES".to_string(),
                valor: "887.00".to_string(),
                fecha: "2026-10-28".to_string(),
                fuente: "BCV".to_string(),
            })
            .unwrap()
        };

        assert_eq!(tasa.id().valor(), "tasa-1");

        assert_eq!(tasa.origen().codigo(), "USD");

        assert_eq!(tasa.destino().codigo(), "VES");

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);

        let DatosEvento::TasaRegistrada(datos) = &eventos[0].datos else {
            panic!("se esperaba TasaRegistrada");
        };

        assert_eq!(datos.tasa_id, "tasa-1");

        assert_eq!(datos.valor, "887.00");

        assert_eq!(datos.fuente, "BCV");
    }

    #[test]
    fn propaga_el_campo_de_una_tasa_invalida() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["tasa-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let error = {
            let mut caso = RegistrarTasa::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudRegistrarTasa {
                origen: "USD".to_string(),
                destino: "USD".to_string(),
                valor: "1".to_string(),
                fecha: "2026-10-28".to_string(),
                fuente: "BCV".to_string(),
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("destino"));

        // Al fallar la validación no debe generarse
        // ningún evento en el libro.
        assert!(almacen.listar().unwrap().is_empty());
    }
}
