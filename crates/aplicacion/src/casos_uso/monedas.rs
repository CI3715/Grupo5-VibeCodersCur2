use crate::puertos::{DatosEvento, EventoLibro};

use dominio::cambio::{Moneda, catalogo_de_fabrica};

/// Moneda base utilizada cuando el usuario todavía
/// no ha registrado ningún cambio.
pub(crate) const MONEDA_BASE_POR_DEFECTO: &str = "USD";

/// Construye el catálogo de monedas disponible para los casos de uso:
/// las de fabrica y despues las propias (MonedaCreada), en orden de creacion.
///
/// Un evento con un codigo que ya esta se ignora: asi una moneda de
/// fabrica nunca se reemplaza.
pub(crate) fn monedas_disponibles(eventos: &[EventoLibro]) -> Vec<Moneda> {
    let mut monedas = catalogo_de_fabrica();

    for evento in eventos {
        if let DatosEvento::MonedaCreada(datos) = &evento.datos
            && !monedas.iter().any(|moneda| moneda.codigo() == datos.codigo)
        {
            monedas.push(Moneda::desde_evento(datos));
        }
    }

    monedas
}

/// Reconstruye la moneda base vigente a partir del libro.
///
/// Los eventos se reciben en orden determinista, por lo que el último
/// MonedaBaseCambiada representa la selección actual en todos los dispositivos.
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

#[cfg(test)]
mod tests {
    use super::*;

    use dominio::cambio::MonedaCreada;

    fn moneda_creada(id: &str, codigo: &str, nombre: &str, decimales: u32) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-10-28T12:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-test".to_string(),
            datos: DatosEvento::MonedaCreada(MonedaCreada {
                codigo: codigo.to_string(),
                nombre: nombre.to_string(),
                simbolo: "$".to_string(),
                decimales,
            }),
        }
    }

    fn codigos(monedas: &[Moneda]) -> Vec<&str> {
        monedas.iter().map(Moneda::codigo).collect()
    }

    #[test]
    fn sin_eventos_devuelve_las_de_fabrica() {
        assert_eq!(
            codigos(&monedas_disponibles(&[])),
            ["VES", "USD", "EUR", "USDT"]
        );
    }

    #[test]
    fn agrega_las_propias_despues_de_las_de_fabrica() {
        let eventos = [
            moneda_creada("e-1", "COP", "Peso colombiano", 2),
            moneda_creada("e-2", "CLP", "Peso chileno", 0),
        ];

        let monedas = monedas_disponibles(&eventos);

        assert_eq!(
            codigos(&monedas),
            ["VES", "USD", "EUR", "USDT", "COP", "CLP"]
        );
        assert_eq!(monedas[5].decimales(), 0);
    }

    #[test]
    fn una_moneda_de_fabrica_nunca_se_reemplaza() {
        let eventos = [moneda_creada("e-1", "USD", "Dolar falso", 8)];

        let monedas = monedas_disponibles(&eventos);

        assert_eq!(codigos(&monedas), ["VES", "USD", "EUR", "USDT"]);
        assert_eq!(monedas[1].nombre(), "Dólar estadounidense");
        assert_eq!(monedas[1].decimales(), 2);
    }

    #[test]
    fn si_un_codigo_se_repite_queda_la_primera() {
        let eventos = [
            moneda_creada("e-1", "COP", "Peso colombiano", 2),
            moneda_creada("e-2", "COP", "Otro", 0),
        ];

        let monedas = monedas_disponibles(&eventos);

        assert_eq!(monedas.len(), 5);
        assert_eq!(monedas[4].nombre(), "Peso colombiano");
    }
}
