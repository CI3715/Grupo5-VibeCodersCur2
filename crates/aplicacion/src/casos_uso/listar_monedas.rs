use dominio::cambio::catalogo_de_fabrica;

/// Representación de una moneda preparada para ser
/// consumida por la interfaz de usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonedaDisponible {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
}

/// Caso de uso encargado de exponer el catálogo
/// de monedas definido por el dominio.
pub struct ListarMonedas;

impl ListarMonedas {
    /// Devuelve las monedas disponibles en el catálogo de fábrica.
    pub fn ejecutar() -> Vec<MonedaDisponible> {
        catalogo_de_fabrica()
            .into_iter()
            // Convierte cada Moneda del dominio a una estructura
            // simple que pueda enviarse a la interfaz.
            .map(|moneda| MonedaDisponible {
                codigo: moneda.codigo().to_string(),
                nombre: moneda.nombre().to_string(),
                simbolo: moneda.simbolo().to_string(),
                decimales: moneda.decimales(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devuelve_el_catalogo_de_fabrica() {
        let monedas = ListarMonedas::ejecutar();

        assert_eq!(monedas.len(), 4);

        assert_eq!(monedas[0].codigo, "VES");
        assert_eq!(monedas[1].codigo, "USD");
        assert_eq!(monedas[2].codigo, "EUR");
        assert_eq!(monedas[3].codigo, "USDT");

        assert!(monedas.iter().all(|moneda| moneda.decimales == 2));
    }
}
