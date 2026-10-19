use dominio::cambio::catalogo_de_fabrica;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonedaDisponible {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
}

pub struct ListarMonedas;

impl ListarMonedas {
    pub fn ejecutar() -> Vec<MonedaDisponible> {
        catalogo_de_fabrica()
            .into_iter()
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
