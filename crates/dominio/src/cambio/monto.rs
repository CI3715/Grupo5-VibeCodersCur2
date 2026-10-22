use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use thiserror::Error;

use super::Moneda;

/// Cantidad de dinero en una moneda.
///
/// La cantidad y la moneda son inseparables: no existe un `Monto` sin moneda
/// (INV-01), y la cantidad tiene siempre exactamente los decimales de su
/// moneda, sin redondeos (INV-03). La única forma de crearlo es indicando
/// la moneda:
///
/// ```
/// use dominio::cambio::{Monto, catalogo_de_fabrica};
///
/// let usd = catalogo_de_fabrica().into_iter().find(|m| m.codigo() == "USD").unwrap();
/// let monto = Monto::desde_texto("1250.5", &usd).unwrap();
///
/// assert_eq!(monto.cantidad().to_string(), "1250.50");
/// assert_eq!(monto.moneda().codigo(), "USD");
/// ```
///
/// Armar un monto sin moneda no compila:
///
/// ```compile_fail
/// use dominio::cambio::Monto;
///
/// let sin_moneda = Monto { cantidad: rust_decimal::Decimal::ONE };
/// ```
///
/// Ni cambiarle la moneda a un monto ya creado:
///
/// ```compile_fail
/// use dominio::cambio::{Monto, catalogo_de_fabrica};
///
/// let mut catalogo = catalogo_de_fabrica().into_iter();
/// let (ves, usd) = (catalogo.next().unwrap(), catalogo.next().unwrap());
/// let mut monto = Monto::desde_texto("100", &ves).unwrap();
/// monto.moneda = usd;
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monto {
    cantidad: Decimal,
    moneda: Moneda,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorMonto {
    #[error("«{texto}» no es una cantidad válida.")]
    TextoInvalido { texto: String },
    #[error("{moneda} admite como máximo {maximo} decimales.")]
    DemasiadosDecimales { moneda: String, maximo: u32 },
    #[error("La cantidad es demasiado grande.")]
    Desbordamiento,
    #[error("No se pueden sumar montos en {a} y en {b} sin una tasa de cambio.")]
    MonedasDistintas { a: String, b: String },
}

impl Monto {
    /// Crea un monto. Rechaza la cantidad si tiene más decimales de los que
    /// admite la moneda, en lugar de redondearla.
    pub fn nuevo(cantidad: Decimal, moneda: &Moneda) -> Result<Monto, ErrorMonto> {
        if cantidad.normalize().scale() > moneda.decimales() {
            return Err(ErrorMonto::DemasiadosDecimales {
                moneda: moneda.codigo().to_string(),
                maximo: moneda.decimales(),
            });
        }

        let mut cantidad = cantidad;
        cantidad.rescale(moneda.decimales());
        // `rescale` no falla: si la cantidad no cabe con esos decimales, usa
        // menos. Eso sería perder precisión, así que se trata como error.
        if cantidad.scale() != moneda.decimales() {
            return Err(ErrorMonto::Desbordamiento);
        }
        if cantidad.is_zero() {
            cantidad.set_sign_positive(true);
        }

        Ok(Monto {
            cantidad,
            moneda: moneda.clone(),
        })
    }

    pub fn cero(moneda: &Moneda) -> Monto {
        Monto::nuevo(Decimal::ZERO, moneda).expect("el cero cabe en cualquier moneda")
    }

    /// Lee una cantidad escrita con punto decimal y sin separador de miles:
    /// `"1250.50"`, `"10"`, `"-50.00"`. Es el formato en que la interfaz
    /// envía los montos.
    pub fn desde_texto(texto: &str, moneda: &Moneda) -> Result<Monto, ErrorMonto> {
        let limpio = texto.trim();
        let sin_signo = limpio.strip_prefix('-').unwrap_or(limpio);
        let (entera, fraccion) = match sin_signo.split_once('.') {
            Some((entera, fraccion)) if !fraccion.is_empty() => (entera, fraccion),
            Some(_) => ("", ""),
            None => (sin_signo, ""),
        };

        // `Decimal::from_str` acepta más formatos (como "1_000") y redondea
        // si hay demasiados dígitos, así que el formato se valida antes.
        let son_digitos = |parte: &str| parte.bytes().all(|b| b.is_ascii_digit());
        if entera.is_empty() || !son_digitos(entera) || !son_digitos(fraccion) {
            return Err(ErrorMonto::TextoInvalido {
                texto: texto.to_string(),
            });
        }

        let decimales_con_valor = fraccion.trim_end_matches('0').len();
        if decimales_con_valor > moneda.decimales() as usize {
            return Err(ErrorMonto::DemasiadosDecimales {
                moneda: moneda.codigo().to_string(),
                maximo: moneda.decimales(),
            });
        }

        let cantidad = Decimal::from_str(limpio).map_err(|_| ErrorMonto::Desbordamiento)?;
        Monto::nuevo(cantidad, moneda)
    }

    /// La cantidad, con exactamente los decimales de la moneda: su
    /// `to_string()` es el texto que se envía a la interfaz (`"1250.50"`).
    pub fn cantidad(&self) -> Decimal {
        self.cantidad
    }

    pub fn moneda(&self) -> &Moneda {
        &self.moneda
    }

    /// Suma dos montos de la misma moneda. Montos de monedas distintas no se
    /// suman sin una tasa explícita (INV-02).
    pub fn sumar(&self, otro: &Monto) -> Result<Monto, ErrorMonto> {
        if self.moneda != otro.moneda {
            return Err(ErrorMonto::MonedasDistintas {
                a: self.moneda.codigo().to_string(),
                b: otro.moneda.codigo().to_string(),
            });
        }

        // Si el resultado no cabe, `checked_add` reduce decimales en lugar de
        // fallar; `Monto::nuevo` lo detecta y lo convierte en error.
        let suma = self
            .cantidad
            .checked_add(otro.cantidad)
            .ok_or(ErrorMonto::Desbordamiento)?;
        Monto::nuevo(suma, &self.moneda)
    }

    /// Resta `otro` de este monto. A diferencia de [`Monto::nuevo`], el
    /// resultado puede quedar negativo: esto es lo que permite calcular un
    /// ajuste (la diferencia entre un monto corregido y el original) sin que
    /// la resta en sí misma sea un error.
    pub fn diferencia(&self, otro: &Monto) -> Result<Monto, ErrorMonto> {
        if self.moneda != otro.moneda {
            return Err(ErrorMonto::MonedasDistintas {
                a: self.moneda.codigo().to_string(),
                b: otro.moneda.codigo().to_string(),
            });
        }

        let resta = self
            .cantidad
            .checked_sub(otro.cantidad)
            .ok_or(ErrorMonto::Desbordamiento)?;
        Monto::nuevo(resta, &self.moneda)
    }
}

impl fmt::Display for Monto {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.cantidad, self.moneda.codigo())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::catalogo_de_fabrica;
    use rust_decimal_macros::dec;

    fn usd() -> Moneda {
        catalogo_de_fabrica()
            .into_iter()
            .find(|m| m.codigo() == "USD")
            .unwrap()
    }

    fn texto(monto: Result<Monto, ErrorMonto>) -> String {
        monto.unwrap().cantidad().to_string()
    }

    #[test]
    fn lee_cantidades_con_punto_decimal() {
        assert_eq!(texto(Monto::desde_texto("1250.50", &usd())), "1250.50");
        assert_eq!(texto(Monto::desde_texto("10", &usd())), "10.00");
        assert_eq!(texto(Monto::desde_texto("7.5", &usd())), "7.50");
        assert_eq!(texto(Monto::desde_texto("-50.00", &usd())), "-50.00");
        assert_eq!(texto(Monto::desde_texto("  3.25 ", &usd())), "3.25");
    }

    #[test]
    fn acepta_ceros_de_mas_al_final_porque_no_cambian_el_valor() {
        assert_eq!(texto(Monto::desde_texto("10.500", &usd())), "10.50");
    }

    #[test]
    fn el_cero_negativo_se_escribe_sin_signo() {
        assert_eq!(texto(Monto::desde_texto("-0.00", &usd())), "0.00");
    }

    #[test]
    fn rechaza_textos_que_no_son_cantidades() {
        for invalido in [
            "", " ", "abc", "1,50", "1.250,50", "1e3", "1_000", ".5", "5.", "--5", "+5", "5-",
            "1.2.3", "$5",
        ] {
            assert_eq!(
                Monto::desde_texto(invalido, &usd()),
                Err(ErrorMonto::TextoInvalido {
                    texto: invalido.to_string()
                }),
                "debería rechazar {invalido:?}"
            );
        }
    }

    #[test]
    fn rechaza_cantidades_demasiado_grandes() {
        let enorme = "9".repeat(40);

        assert_eq!(
            Monto::desde_texto(&enorme, &usd()),
            Err(ErrorMonto::Desbordamiento)
        );
        // Cabe sin decimales, pero no con los 2 que exige la moneda.
        assert_eq!(
            Monto::nuevo(Decimal::MAX, &usd()),
            Err(ErrorMonto::Desbordamiento)
        );
    }

    #[test]
    fn sumar_monedas_iguales_conserva_la_moneda() {
        let a = Monto::nuevo(dec!(10.25), &usd()).unwrap();
        let b = Monto::nuevo(dec!(4.75), &usd()).unwrap();

        let suma = a.sumar(&b).unwrap();

        assert_eq!(suma.cantidad().to_string(), "15.00");
        assert_eq!(suma.moneda(), &usd());
    }

    #[test]
    fn diferencia_puede_dar_negativo() {
        let a = Monto::nuevo(dec!(30.00), &usd()).unwrap();
        let b = Monto::nuevo(dec!(50.00), &usd()).unwrap();

        let resta = a.diferencia(&b).unwrap();

        assert_eq!(resta.cantidad().to_string(), "-20.00");
        assert_eq!(resta.moneda(), &usd());
    }

    #[test]
    fn diferencia_entre_monedas_distintas_falla() {
        let usd = usd();
        let ves = catalogo_de_fabrica()
            .into_iter()
            .find(|m| m.codigo() == "VES")
            .unwrap();

        let a = Monto::nuevo(dec!(10.00), &usd).unwrap();
        let b = Monto::nuevo(dec!(10.00), &ves).unwrap();

        assert_eq!(
            a.diferencia(&b),
            Err(ErrorMonto::MonedasDistintas {
                a: "USD".to_string(),
                b: "VES".to_string(),
            })
        );
    }

    #[test]
    fn sumar_detecta_el_desbordamiento() {
        // 3 × 10^26 cabe con 2 decimales; 9 × 10^26 ya no.
        let grande = Monto::desde_texto(&format!("3{}", "0".repeat(26)), &usd()).unwrap();
        let doble = grande.sumar(&grande).unwrap();

        assert_eq!(doble.sumar(&grande), Err(ErrorMonto::Desbordamiento));
    }

    #[test]
    fn cero_tiene_los_decimales_de_la_moneda() {
        assert_eq!(Monto::cero(&usd()).cantidad().to_string(), "0.00");
    }

    #[test]
    fn se_muestra_con_cantidad_y_codigo() {
        let monto = Monto::desde_texto("300", &usd()).unwrap();

        assert_eq!(monto.to_string(), "300.00 USD");
    }

    #[test]
    fn los_errores_se_explican_en_espanol() {
        assert_eq!(
            Monto::desde_texto("10.005", &usd())
                .unwrap_err()
                .to_string(),
            "USD admite como máximo 2 decimales."
        );
        assert_eq!(
            Monto::desde_texto("abc", &usd()).unwrap_err().to_string(),
            "«abc» no es una cantidad válida."
        );
    }
}
