use std::str::FromStr;

use rust_decimal::Decimal;
use thiserror::Error;

use crate::libro::{Fecha, TasaRegistrada};

use super::{ErrorMonto, Moneda, Monto};

/// Identificador estable de una tasa registrada.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdTasa(String);

impl IdTasa {
    pub fn nuevo(valor: &str) -> IdTasa {
        IdTasa(valor.to_string())
    }

    pub fn valor(&self) -> &str {
        &self.0
    }
}

/// Tasa de cambio entre dos monedas del catálogo.
///
/// El valor indica cuántas unidades de la moneda de destino
/// equivalen a una unidad de la moneda de origen.
///
/// Ejemplo:
/// 1 USD = 887 VES
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tasa {
    id: IdTasa,
    origen: Moneda,
    destino: Moneda,
    valor: Decimal,
    fecha: Fecha,
    fuente: String,
}

/// Errores que pueden ocurrir al registrar o reconstruir una tasa.
///
/// `campo()` permite que la capa exterior sepa junto a qué
/// campo del formulario debe mostrar el mensaje.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorTasa {
    #[error("La moneda de origen «{codigo}» no está en el catálogo.")]
    OrigenDesconocido { codigo: String },

    #[error("La moneda de destino «{codigo}» no está en el catálogo.")]
    DestinoDesconocido { codigo: String },

    #[error("La moneda de destino debe ser distinta de la moneda de origen.")]
    MonedasIguales,

    #[error("«{texto}» no es un valor de tasa válido.")]
    ValorInvalido { texto: String },

    #[error("El valor de la tasa debe ser mayor que cero.")]
    ValorNoPositivo,

    #[error("Una tasa admite como máximo 8 decimales.")]
    DemasiadosDecimales,

    #[error("La fecha de la tasa es obligatoria.")]
    FechaVacia,

    #[error("«{texto}» no es una fecha válida.")]
    FechaInvalida { texto: String },

    #[error("La fecha no puede ser posterior a hoy.")]
    FechaFutura,

    #[error("La fuente de la tasa es obligatoria.")]
    FuenteVacia,
}

impl ErrorTasa {
    /// Devuelve el campo del formulario asociado al error.
    pub fn campo(&self) -> &str {
        match self {
            ErrorTasa::OrigenDesconocido { .. } => "origen",

            ErrorTasa::DestinoDesconocido { .. } | ErrorTasa::MonedasIguales => "destino",

            ErrorTasa::ValorInvalido { .. }
            | ErrorTasa::ValorNoPositivo
            | ErrorTasa::DemasiadosDecimales => "valor",

            ErrorTasa::FechaVacia | ErrorTasa::FechaInvalida { .. } | ErrorTasa::FechaFutura => {
                "fecha"
            }

            ErrorTasa::FuenteVacia => "fuente",
        }
    }
}

impl Tasa {
    /// Valida y registra una tasa.
    ///
    /// Recibe el catálogo completo como parámetro para que pueda
    /// trabajar tanto con monedas de fábrica como con monedas propias.
    #[allow(clippy::too_many_arguments)] // Agrupar esto en un struct es decisión de Daniela, no la tomo por mi cuenta.
    pub fn registrar(
        id: IdTasa,
        catalogo: &[Moneda],
        origen: &str,
        destino: &str,
        valor: &str,
        fecha: &str,
        fuente: &str,
        hoy: Fecha,
    ) -> Result<Tasa, ErrorTasa> {
        let codigo_origen = origen.trim().to_uppercase();
        let codigo_destino = destino.trim().to_uppercase();

        // Ambas monedas deben existir en el catálogo.
        let origen = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo_origen.as_str())
            .cloned()
            .ok_or_else(|| ErrorTasa::OrigenDesconocido {
                codigo: codigo_origen.clone(),
            })?;

        let destino = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo_destino.as_str())
            .cloned()
            .ok_or_else(|| ErrorTasa::DestinoDesconocido {
                codigo: codigo_destino.clone(),
            })?;

        // Una tasa entre una moneda y ella misma no tiene sentido.
        if origen.codigo() == destino.codigo() {
            return Err(ErrorTasa::MonedasIguales);
        }

        let valor = parsear_valor(valor)?;

        // Reutilizamos Fecha del dominio para mantener el mismo
        // formato AAAA-MM-DD utilizado por los movimientos.
        // Una fecha vacía tiene un error específico para que
        // la interfaz indique que el campo es obligatorio.
        let fecha = fecha.trim();

        if fecha.is_empty() {
            return Err(ErrorTasa::FechaVacia);
        }

        let fecha = Fecha::desde_texto(fecha).map_err(|_| ErrorTasa::FechaInvalida {
            texto: fecha.to_string(),
        })?;

        if fecha > hoy {
            return Err(ErrorTasa::FechaFutura);
        }

        let fuente = fuente.trim();

        if fuente.is_empty() {
            return Err(ErrorTasa::FuenteVacia);
        }

        Ok(Tasa {
            id,
            origen,
            destino,
            valor,
            fecha,
            fuente: fuente.to_string(),
        })
    }

    /// Reconstruye una tasa que ya fue registrada previamente.
    ///
    /// No aplica nuevamente las reglas de registro, pero sí necesita
    /// el catálogo para recuperar las monedas asociadas a sus códigos.
    pub fn desde_evento(evento: &TasaRegistrada, catalogo: &[Moneda]) -> Result<Tasa, ErrorTasa> {
        let origen = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == evento.origen.as_str())
            .cloned()
            .ok_or_else(|| ErrorTasa::OrigenDesconocido {
                codigo: evento.origen.clone(),
            })?;

        let destino = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == evento.destino.as_str())
            .cloned()
            .ok_or_else(|| ErrorTasa::DestinoDesconocido {
                codigo: evento.destino.clone(),
            })?;

        let valor = Decimal::from_str(&evento.valor).map_err(|_| ErrorTasa::ValorInvalido {
            texto: evento.valor.clone(),
        })?;

        let fecha = Fecha::desde_texto(&evento.fecha).map_err(|_| ErrorTasa::FechaInvalida {
            texto: evento.fecha.clone(),
        })?;

        Ok(Tasa {
            id: IdTasa::nuevo(&evento.tasa_id),
            origen,
            destino,
            valor,
            fecha,
            fuente: evento.fuente.clone(),
        })
    }

    /// Genera el evento inmutable que representa el registro
    /// de esta tasa.
    pub fn evento_registro(&self) -> TasaRegistrada {
        TasaRegistrada {
            tasa_id: self.id.valor().to_string(),
            origen: self.origen.codigo().to_string(),
            destino: self.destino.codigo().to_string(),
            valor: self.valor.to_string(),
            fecha: self.fecha.to_string(),
            fuente: self.fuente.clone(),
        }
    }

    pub fn id(&self) -> &IdTasa {
        &self.id
    }

    pub fn origen(&self) -> &Moneda {
        &self.origen
    }

    pub fn destino(&self) -> &Moneda {
        &self.destino
    }

    pub fn valor(&self) -> Decimal {
        self.valor
    }

    pub fn fecha(&self) -> Fecha {
        self.fecha
    }

    pub fn fuente(&self) -> &str {
        &self.fuente
    }

    /// Convierte una cantidad en el sentido declarado por la tasa.
    ///
    /// No redondea: el redondeo debe ocurrir una sola vez al final
    /// de la consolidación del patrimonio.
    pub fn convertir_directa(&self, cantidad: Decimal) -> Decimal {
        cantidad * self.valor
    }

    /// Convierte una cantidad utilizando la tasa en sentido inverso.
    ///
    /// Si 1 USD = 887 VES, convertir VES a USD equivale a
    /// dividir entre 887. Tampoco se redondea aquí.
    pub fn convertir_inversa(&self, cantidad: Decimal) -> Decimal {
        cantidad / self.valor
    }
}

/// Selecciona la tasa aplicable para una fecha de consulta.
///
/// `tasas` debe conservar el orden determinista del libro: momento de
/// registro, dispositivo de origen e identificador.
///
/// Primero se consideran únicamente las tasas cuya fecha sea menor
/// o igual a la fecha consultada. Entre ellas se selecciona la fecha
/// más reciente. Si existen varias tasas en esa misma fecha, gana
/// la última según el orden determinista del libro.
pub fn seleccionar_tasa_vigente(tasas: &[Tasa], fecha_consulta: Fecha) -> Option<&Tasa> {
    let mut seleccionada: Option<&Tasa> = None;

    for tasa in tasas.iter().filter(|tasa| tasa.fecha() <= fecha_consulta) {
        match seleccionada {
            None => {
                seleccionada = Some(tasa);
            }

            // El >= es intencional:
            // si tienen la misma fecha, gana la última según el orden
            // determinista de los eventos.
            Some(actual) if tasa.fecha() >= actual.fecha() => {
                seleccionada = Some(tasa);
            }

            Some(_) => {}
        }
    }

    seleccionada
}

/// Valida el valor textual de la tasa.
///
/// Las tasas admiten como máximo ocho cifras después del punto
/// decimal y deben ser estrictamente mayores que cero.
fn parsear_valor(texto: &str) -> Result<Decimal, ErrorTasa> {
    let limpio = texto.trim();

    // Permitimos el signo negativo durante el análisis para poder
    // devolver específicamente ValorNoPositivo después.
    let sin_signo = limpio.strip_prefix('-').unwrap_or(limpio);

    let (entera, fraccion) = match sin_signo.split_once('.') {
        Some((entera, fraccion)) if !fraccion.is_empty() => (entera, fraccion),

        Some(_) => {
            return Err(ErrorTasa::ValorInvalido {
                texto: texto.to_string(),
            });
        }

        None => (sin_signo, ""),
    };

    let son_digitos = |parte: &str| parte.bytes().all(|b| b.is_ascii_digit());

    if entera.is_empty() || !son_digitos(entera) || !son_digitos(fraccion) {
        return Err(ErrorTasa::ValorInvalido {
            texto: texto.to_string(),
        });
    }

    if fraccion.len() > 8 {
        return Err(ErrorTasa::DemasiadosDecimales);
    }

    let valor = Decimal::from_str(limpio).map_err(|_| ErrorTasa::ValorInvalido {
        texto: texto.to_string(),
    })?;

    if valor <= Decimal::ZERO {
        return Err(ErrorTasa::ValorNoPositivo);
    }

    Ok(valor)
}

/// Describe cómo debe convertirse un subtotal hacia
/// la moneda base.
///
/// Si la moneda del monto ya es la moneda base,
/// `tasa` puede ser None.
///
/// Si `inversa` es false:
///     origen --tasa--> base
///
/// Si `inversa` es true:
///     base --tasa--> origen
/// y para convertir se utiliza 1 / valor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionMoneda {
    monto: Monto,
    tasa: Option<Tasa>,
    inversa: bool,
}

impl ConversionMoneda {
    /// Un monto que ya está expresado en la moneda base
    /// no necesita ninguna tasa.
    pub fn sin_tasa(monto: Monto) -> Self {
        Self {
            monto,
            tasa: None,
            inversa: false,
        }
    }

    /// Un monto que necesita una tasa explícita
    /// para convertirse a la moneda base.
    pub fn con_tasa(monto: Monto, tasa: Tasa, inversa: bool) -> Self {
        Self {
            monto,
            tasa: Some(tasa),
            inversa,
        }
    }
}

/// Errores posibles durante una consolidación.
///
/// En particular, INV-02 prohíbe sumar monedas
/// distintas cuando no existe una tasa explícita.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorConversion {
    #[error("Falta una tasa de {origen} a {destino}.")]
    TasaFaltante { origen: String, destino: String },

    #[error(
        "La tasa {origen_tasa}→{destino_tasa} no corresponde a la conversión {origen}→{destino}."
    )]
    TasaIncompatible {
        origen: String,
        destino: String,
        origen_tasa: String,
        destino_tasa: String,
    },

    #[error(transparent)]
    Monto(ErrorMonto),
}

/// Valora un monto en la moneda base usando la tasa vigente en la fecha del
/// movimiento. No usa tasas cruzadas ni redondea el resultado.
pub fn valorar_monto_en_moneda_base(
    monto: &Monto,
    moneda_base: &Moneda,
    fecha: Fecha,
    tasas: &[Tasa],
) -> Result<Decimal, ErrorConversion> {
    let moneda_origen = monto.moneda();
    if moneda_origen.codigo() == moneda_base.codigo() {
        return Ok(monto.cantidad());
    }

    if let Some(tasa) =
        tasa_vigente_para_par(tasas, moneda_origen.codigo(), moneda_base.codigo(), fecha)
    {
        return monto
            .cantidad()
            .checked_mul(tasa.valor())
            .ok_or(ErrorConversion::Monto(ErrorMonto::Desbordamiento));
    }

    if let Some(tasa) =
        tasa_vigente_para_par(tasas, moneda_base.codigo(), moneda_origen.codigo(), fecha)
    {
        return monto
            .cantidad()
            .checked_div(tasa.valor())
            .ok_or(ErrorConversion::Monto(ErrorMonto::Desbordamiento));
    }

    Err(ErrorConversion::TasaFaltante {
        origen: moneda_origen.codigo().to_string(),
        destino: moneda_base.codigo().to_string(),
    })
}

fn tasa_vigente_para_par<'a>(
    tasas: &'a [Tasa],
    origen: &str,
    destino: &str,
    fecha: Fecha,
) -> Option<&'a Tasa> {
    let mut seleccionada: Option<&Tasa> = None;
    for tasa in tasas.iter().filter(|tasa| {
        tasa.origen().codigo() == origen
            && tasa.destino().codigo() == destino
            && tasa.fecha() <= fecha
    }) {
        if seleccionada.is_none_or(|actual| tasa.fecha() >= actual.fecha()) {
            seleccionada = Some(tasa);
        }
    }
    seleccionada
}

/// Consolida varios subtotales en una moneda base.
///
/// IMPORTANTE:
/// - Las conversiones utilizan Decimal exacto.
/// - No se redondea cada conversión.
/// - Se suman primero todos los valores con precisión completa.
/// - El redondeo ocurre UNA sola vez al final, según los
///   decimales de la moneda base.
pub fn consolidar_en_moneda_base(
    moneda_base: &Moneda,
    conversiones: &[ConversionMoneda],
) -> Result<Monto, ErrorConversion> {
    let mut total = Decimal::ZERO;

    for conversion in conversiones {
        let origen = conversion.monto.moneda();

        let convertido = if origen.codigo() == moneda_base.codigo() {
            // Ya está expresado en la moneda base.
            conversion.monto.cantidad()
        } else {
            let tasa = conversion
                .tasa
                .as_ref()
                .ok_or_else(|| ErrorConversion::TasaFaltante {
                    origen: origen.codigo().to_string(),
                    destino: moneda_base.codigo().to_string(),
                })?;

            if conversion.inversa {
                // Para una conversión inversa esperamos:
                //
                // base -> origen
                //
                // Ejemplo:
                // USD -> VES
                // para convertir VES -> USD.
                if tasa.origen().codigo() != moneda_base.codigo()
                    || tasa.destino().codigo() != origen.codigo()
                {
                    return Err(ErrorConversion::TasaIncompatible {
                        origen: origen.codigo().to_string(),
                        destino: moneda_base.codigo().to_string(),
                        origen_tasa: tasa.origen().codigo().to_string(),
                        destino_tasa: tasa.destino().codigo().to_string(),
                    });
                }

                tasa.convertir_inversa(conversion.monto.cantidad())
            } else {
                // Para una conversión directa esperamos:
                //
                // origen -> base
                if tasa.origen().codigo() != origen.codigo()
                    || tasa.destino().codigo() != moneda_base.codigo()
                {
                    return Err(ErrorConversion::TasaIncompatible {
                        origen: origen.codigo().to_string(),
                        destino: moneda_base.codigo().to_string(),
                        origen_tasa: tasa.origen().codigo().to_string(),
                        destino_tasa: tasa.destino().codigo().to_string(),
                    });
                }

                tasa.convertir_directa(conversion.monto.cantidad())
            }
        };

        // Sumamos todavía con toda la precisión Decimal.
        total = total
            .checked_add(convertido)
            .ok_or(ErrorConversion::Monto(ErrorMonto::Desbordamiento))?;
    }

    // INV-03:
    // el redondeo ocurre solamente aquí,
    // después de haber sumado todas las conversiones.
    let total_redondeado = total.round_dp(moneda_base.decimales());

    Monto::nuevo(total_redondeado, moneda_base).map_err(ErrorConversion::Monto)
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::cambio::catalogo_de_fabrica;

    fn hoy() -> Fecha {
        Fecha::desde_texto("2026-10-28").unwrap()
    }

    fn tasa(valor: &str, fecha: &str) -> Result<Tasa, ErrorTasa> {
        Tasa::registrar(
            IdTasa::nuevo("t-1"),
            &catalogo_de_fabrica(),
            "USD",
            "VES",
            valor,
            fecha,
            "BCV",
            hoy(),
        )
    }

    #[test]
    fn registra_una_tasa_valida() {
        let tasa = tasa("887.00000000", "2026-10-28").unwrap();

        assert_eq!(tasa.origen().codigo(), "USD");

        assert_eq!(tasa.destino().codigo(), "VES");

        assert_eq!(tasa.valor().to_string(), "887.00000000");

        assert_eq!(tasa.fuente(), "BCV");
    }

    #[test]
    fn rechaza_monedas_desconocidas_o_iguales() {
        let catalogo = catalogo_de_fabrica();

        let origen = Tasa::registrar(
            IdTasa::nuevo("t-1"),
            &catalogo,
            "ABC",
            "VES",
            "1",
            "2026-10-28",
            "fuente",
            hoy(),
        )
        .unwrap_err();

        assert_eq!(origen.campo(), "origen");

        let destino = Tasa::registrar(
            IdTasa::nuevo("t-1"),
            &catalogo,
            "USD",
            "ABC",
            "1",
            "2026-10-28",
            "fuente",
            hoy(),
        )
        .unwrap_err();

        assert_eq!(destino.campo(), "destino");

        let iguales = Tasa::registrar(
            IdTasa::nuevo("t-1"),
            &catalogo,
            "USD",
            "USD",
            "1",
            "2026-10-28",
            "fuente",
            hoy(),
        )
        .unwrap_err();

        assert_eq!(iguales, ErrorTasa::MonedasIguales);
    }

    #[test]
    fn rechaza_valor_cero_negativo_o_con_mas_de_ocho_decimales() {
        for valor in ["0", "-1"] {
            let error = tasa(valor, "2026-10-28").unwrap_err();

            assert_eq!(error, ErrorTasa::ValorNoPositivo);

            assert_eq!(error.campo(), "valor");
        }

        assert_eq!(
            tasa("1.123456789", "2026-10-28").unwrap_err(),
            ErrorTasa::DemasiadosDecimales
        );
    }

    #[test]
    fn rechaza_fecha_futura_y_fuente_vacia() {
        assert_eq!(tasa("1", "2026-10-29").unwrap_err(), ErrorTasa::FechaFutura);

        let error = Tasa::registrar(
            IdTasa::nuevo("t-1"),
            &catalogo_de_fabrica(),
            "USD",
            "VES",
            "1",
            "2026-10-28",
            "   ",
            hoy(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorTasa::FuenteVacia);

        assert_eq!(error.campo(), "fuente");
    }

    #[test]
    fn selecciona_fecha_mas_reciente_y_en_empate_la_ultima_registrada() {
        let catalogo = catalogo_de_fabrica();

        let crear = |id: &str, valor: &str, fecha: &str| {
            Tasa::registrar(
                IdTasa::nuevo(id),
                &catalogo,
                "USD",
                "VES",
                valor,
                fecha,
                "BCV",
                hoy(),
            )
            .unwrap()
        };

        let tasas = vec![
            crear("t-1", "880", "2026-10-20"),
            crear("t-2", "887", "2026-10-23"),
            crear("t-3", "890", "2026-10-23"),
            // Está registrada después, pero su fecha es
            // posterior a la consulta y no debe utilizarse.
            crear("t-4", "900", "2026-10-27"),
        ];

        let consulta = Fecha::desde_texto("2026-10-23").unwrap();

        let vigente = seleccionar_tasa_vigente(&tasas, consulta).unwrap();

        // t-2 y t-3 tienen la fecha más reciente permitida.
        // t-3 gana porque fue registrada después.
        assert_eq!(vigente.id().valor(), "t-3");

        assert_eq!(vigente.valor().to_string(), "890");
    }

    #[test]
    fn valora_cada_gasto_con_la_tasa_de_su_fecha() {
        let catalogo = catalogo_de_fabrica();
        let hoy = Fecha::desde_texto("2026-11-30").unwrap();
        let crear = |id: &str, valor: &str, fecha: &str| {
            Tasa::registrar(
                IdTasa::nuevo(id),
                &catalogo,
                "USD",
                "VES",
                valor,
                fecha,
                "BCV",
                hoy,
            )
            .unwrap()
        };
        let tasas = [
            crear("t-nov-01", "887", "2026-11-01"),
            crear("t-nov-20", "900", "2026-11-20"),
        ];

        let tasa_pizza =
            seleccionar_tasa_vigente(&tasas, Fecha::desde_texto("2026-11-10").unwrap()).unwrap();
        let tasa_gasto_posterior =
            seleccionar_tasa_vigente(&tasas, Fecha::desde_texto("2026-11-22").unwrap()).unwrap();

        assert_eq!(tasa_pizza.valor(), Decimal::from(887));
        assert_eq!(
            tasa_pizza.convertir_directa(Decimal::from(30)),
            Decimal::from(26610)
        );
        assert_eq!(tasa_gasto_posterior.valor(), Decimal::from(900));
        assert!(
            seleccionar_tasa_vigente(&tasas, Fecha::desde_texto("2026-10-31").unwrap()).is_none()
        );
    }

    #[test]
    fn valora_un_gasto_con_tasa_directa_de_su_fecha_sin_redondear() {
        let catalogo = catalogo_de_fabrica();
        let hoy = Fecha::desde_texto("2026-11-30").unwrap();
        let crear = |id: &str, valor: &str, fecha: &str| {
            Tasa::registrar(
                IdTasa::nuevo(id),
                &catalogo,
                "USD",
                "VES",
                valor,
                fecha,
                "BCV",
                hoy,
            )
            .unwrap()
        };
        let usd = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "USD")
            .unwrap();
        let ves = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "VES")
            .unwrap();
        let gasto = Monto::desde_texto("30", usd).unwrap();
        let tasas = [
            crear("t-nov-01", "887", "2026-11-01"),
            crear("t-nov-20", "900", "2026-11-20"),
        ];

        assert_eq!(
            valorar_monto_en_moneda_base(
                &gasto,
                ves,
                Fecha::desde_texto("2026-11-10").unwrap(),
                &tasas,
            )
            .unwrap(),
            Decimal::from(26610)
        );
    }

    #[test]
    fn valora_un_gasto_con_tasa_inversa_y_rechaza_tasas_cruzadas() {
        let catalogo = catalogo_de_fabrica();
        let hoy = Fecha::desde_texto("2026-11-30").unwrap();
        let tasa = Tasa::registrar(
            IdTasa::nuevo("t-usd-ves"),
            &catalogo,
            "USD",
            "VES",
            "887",
            "2026-11-01",
            "BCV",
            hoy,
        )
        .unwrap();
        let usd = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "USD")
            .unwrap();
        let ves = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "VES")
            .unwrap();
        let monto_ves = Monto::desde_texto("88700", ves).unwrap();

        assert_eq!(
            valorar_monto_en_moneda_base(
                &monto_ves,
                usd,
                Fecha::desde_texto("2026-11-10").unwrap(),
                std::slice::from_ref(&tasa),
            )
            .unwrap(),
            Decimal::from(100)
        );

        let euro = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "EUR")
            .unwrap();
        let tasa_cruzada = Tasa::registrar(
            IdTasa::nuevo("t-eur-ves"),
            &catalogo,
            "EUR",
            "VES",
            "1000",
            "2026-11-01",
            "BCV",
            hoy,
        )
        .unwrap();
        let monto_eur = Monto::desde_texto("10", euro).unwrap();

        assert_eq!(
            valorar_monto_en_moneda_base(
                &monto_eur,
                usd,
                Fecha::desde_texto("2026-11-10").unwrap(),
                &[tasa_cruzada],
            ),
            Err(ErrorConversion::TasaFaltante {
                origen: "EUR".to_string(),
                destino: "USD".to_string(),
            })
        );
    }

    #[test]
    fn conversion_directa_e_inversa_no_redondean() {
        let tasa = tasa("887", "2026-10-28").unwrap();

        assert_eq!(
            tasa.convertir_directa(Decimal::from(200)),
            Decimal::from(177400)
        );

        assert_eq!(
            tasa.convertir_inversa(Decimal::from(88700)),
            Decimal::from(100)
        );
    }

    #[test]
    fn inv02_no_consolida_monedas_distintas_sin_tasa() {
        let catalogo = catalogo_de_fabrica();

        let ves = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "VES")
            .unwrap();

        let usd = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "USD")
            .unwrap();

        let monto = Monto::desde_texto("100", ves).unwrap();

        let error =
            consolidar_en_moneda_base(usd, &[ConversionMoneda::sin_tasa(monto)]).unwrap_err();

        assert_eq!(
            error,
            ErrorConversion::TasaFaltante {
                origen: "VES".to_string(),
                destino: "USD".to_string(),
            }
        );
    }

    #[test]
    fn consolida_utilizando_una_tasa_inversa() {
        let catalogo = catalogo_de_fabrica();

        let ves = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "VES")
            .unwrap();

        let usd = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "USD")
            .unwrap();

        // Tenemos USD -> VES...
        let tasa = Tasa::registrar(
            IdTasa::nuevo("t-1"),
            &catalogo,
            "USD",
            "VES",
            "887",
            "2026-10-20",
            "BCV",
            hoy(),
        )
        .unwrap();

        // ...pero queremos convertir VES -> USD.
        let monto = Monto::desde_texto("88700", ves).unwrap();

        let total =
            consolidar_en_moneda_base(usd, &[ConversionMoneda::con_tasa(monto, tasa, true)])
                .unwrap();

        assert_eq!(total.cantidad().to_string(), "100.00");
    }

    #[test]
    fn rechaza_fecha_vacia_como_campo_obligatorio() {
        let error = tasa("1", "").unwrap_err();

        assert_eq!(error, ErrorTasa::FechaVacia);

        assert_eq!(error.campo(), "fecha");

        assert_eq!(error.to_string(), "La fecha de la tasa es obligatoria.");
    }

    #[test]
    fn redondea_una_sola_vez_al_final() {
        let catalogo = catalogo_de_fabrica();

        let ves = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "VES")
            .unwrap();

        let eur = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "EUR")
            .unwrap();

        let usd = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == "USD")
            .unwrap();

        // Cada conversión produce 0.005 USD.
        let tasa_ves = Tasa::registrar(
            IdTasa::nuevo("t-ves"),
            &catalogo,
            "VES",
            "USD",
            "0.005",
            "2026-10-20",
            "Prueba",
            hoy(),
        )
        .unwrap();

        let tasa_eur = Tasa::registrar(
            IdTasa::nuevo("t-eur"),
            &catalogo,
            "EUR",
            "USD",
            "0.005",
            "2026-10-20",
            "Prueba",
            hoy(),
        )
        .unwrap();

        let ves_uno = Monto::desde_texto("1", ves).unwrap();

        let eur_uno = Monto::desde_texto("1", eur).unwrap();

        let total = consolidar_en_moneda_base(
            usd,
            &[
                ConversionMoneda::con_tasa(ves_uno, tasa_ves, false),
                ConversionMoneda::con_tasa(eur_uno, tasa_eur, false),
            ],
        )
        .unwrap();

        // 0.005 + 0.005 = 0.010
        // y recién entonces se redondea a 2 decimales.
        assert_eq!(total.cantidad().to_string(), "0.01");
    }
}
