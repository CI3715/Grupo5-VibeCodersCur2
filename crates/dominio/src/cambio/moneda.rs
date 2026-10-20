use rust_decimal::Decimal;
use thiserror::Error;

/// Moneda del catálogo: código (`USD`), nombre, símbolo y número de decimales.
///
/// El número de decimales fija la precisión de todo [`Monto`](super::Monto)
/// en esta moneda (INV-03).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Moneda {
    codigo: String,
    nombre: String,
    simbolo: String,
    decimales: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorMoneda {
    #[error("El código de la moneda no puede estar vacío.")]
    CodigoVacio,
    #[error("Una moneda admite como máximo {maximo} decimales.")]
    DemasiadosDecimales { maximo: u32 },
}

impl Moneda {
    /// Crea una moneda. El código se guarda en mayúsculas y sin espacios
    /// alrededor (`" usd "` queda como `"USD"`).
    pub fn nueva(
        codigo: &str,
        nombre: &str,
        simbolo: &str,
        decimales: u32,
    ) -> Result<Moneda, ErrorMoneda> {
        let codigo = codigo.trim().to_uppercase();
        if codigo.is_empty() {
            return Err(ErrorMoneda::CodigoVacio);
        }
        if decimales > Decimal::MAX_SCALE {
            return Err(ErrorMoneda::DemasiadosDecimales {
                maximo: Decimal::MAX_SCALE,
            });
        }

        Ok(Moneda {
            codigo,
            nombre: nombre.trim().to_string(),
            simbolo: simbolo.trim().to_string(),
            decimales,
        })
    }

    pub fn codigo(&self) -> &str {
        &self.codigo
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    pub fn simbolo(&self) -> &str {
        &self.simbolo
    }

    pub fn decimales(&self) -> u32 {
        self.decimales
    }
}

/// Monedas que trae la aplicación de fábrica (RF-CAM-01), todas con 2 decimales.
pub fn catalogo_de_fabrica() -> Vec<Moneda> {
    [
        ("VES", "Bolívar", "Bs."),
        ("USD", "Dólar estadounidense", "$"),
        ("EUR", "Euro", "€"),
        ("USDT", "Tether", "USDT"),
    ]
    .into_iter()
    .map(|(codigo, nombre, simbolo)| Moneda {
        codigo: codigo.to_string(),
        nombre: nombre.to_string(),
        simbolo: simbolo.to_string(),
        decimales: 2,
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_catalogo_trae_ves_usd_eur_y_usdt_con_2_decimales() {
        let catalogo = catalogo_de_fabrica();

        let codigos: Vec<&str> = catalogo.iter().map(Moneda::codigo).collect();
        assert_eq!(codigos, ["VES", "USD", "EUR", "USDT"]);
        assert!(catalogo.iter().all(|moneda| moneda.decimales() == 2));
    }

    #[test]
    fn el_catalogo_trae_nombre_y_simbolo_de_cada_moneda() {
        let catalogo = catalogo_de_fabrica();

        let ves = &catalogo[0];
        assert_eq!((ves.nombre(), ves.simbolo()), ("Bolívar", "Bs."));
        assert!(
            catalogo
                .iter()
                .all(|m| !m.nombre().is_empty() && !m.simbolo().is_empty())
        );
    }

    #[test]
    fn el_codigo_se_normaliza_a_mayusculas_sin_espacios() {
        let moneda = Moneda::nueva(" cop ", "Peso colombiano", "$", 2).unwrap();

        assert_eq!(moneda.codigo(), "COP");
    }

    #[test]
    fn rechaza_un_codigo_vacio() {
        assert_eq!(
            Moneda::nueva("   ", "Sin código", "?", 2),
            Err(ErrorMoneda::CodigoVacio)
        );
    }

    #[test]
    fn rechaza_mas_decimales_de_los_que_se_pueden_representar() {
        assert!(Moneda::nueva("BTC", "Bitcoin", "₿", 28).is_ok());
        assert_eq!(
            Moneda::nueva("XXX", "Demasiados decimales", "?", 29),
            Err(ErrorMoneda::DemasiadosDecimales { maximo: 28 })
        );
    }
}
