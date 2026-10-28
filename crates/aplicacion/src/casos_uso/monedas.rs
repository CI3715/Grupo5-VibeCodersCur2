use crate::puertos::EventoLibro;

use dominio::cambio::{Moneda, catalogo_de_fabrica};

/// Moneda base utilizada cuando el usuario todavía
/// no ha registrado ningún cambio.
pub(crate) const MONEDA_BASE_POR_DEFECTO: &str = "USD";

/// Construye el catálogo de monedas disponible para los casos de uso.
///
/// Por ahora contiene únicamente las monedas de fábrica.
/// Cuando se integre el trabajo de Rojas, este será el único lugar
/// que tendremos que ampliar para incorporar las MonedaCreada.
///
/// Recibimos los eventos desde ahora para que la firma no tenga
/// que cambiar cuando agreguemos las monedas propias.
pub(crate) fn monedas_disponibles(_eventos: &[EventoLibro]) -> Vec<Moneda> {
    catalogo_de_fabrica()
}

/// Reconstruye la moneda base vigente a partir del libro.
///
/// Los eventos se reciben en orden de inserción, por lo que
/// el último MonedaBaseCambiada representa la selección actual.
///
/// Si nunca hubo un cambio, la moneda base es USD.
pub(crate) fn moneda_base_vigente(eventos: &[EventoLibro]) -> String {
    eventos
        .iter()
        .filter_map(|evento| match &evento.datos {
            crate::puertos::DatosEvento::MonedaBaseCambiada(datos) => Some(datos.codigo.clone()),

            _ => None,
        })
        .next_back()
        .unwrap_or_else(|| MONEDA_BASE_POR_DEFECTO.to_string())
}
