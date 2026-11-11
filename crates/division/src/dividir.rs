use rust_decimal::Decimal;

use crate::error::ErrorDivision;

/// 999.999.999.999.999,99; margen para sumar balances sin desborde.
const MAXIMO_CENTIMOS: i128 = 99_999_999_999_999_999;
/// 100% en centesimas.
const CIEN_POR_CIENTO: i128 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoRegla {
    Iguales,
    Porcentajes,
    Montos,
}

/// `valor`: porcentaje o monto; en partes iguales se ignora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participante {
    pub usuario: String,
    pub valor: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regla {
    pub tipo: TipoRegla,
    pub participantes: Vec<Participante>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parte {
    pub usuario: String,
    pub monto: Decimal,
    pub con_residuo: bool,
}

/// Divide el monto segun la regla. Partes en orden alfabetico de usuario.
pub fn dividir(monto: Decimal, regla: &Regla) -> Result<Vec<Parte>, ErrorDivision> {
    let total = total_en_centimos(monto)?;
    let participantes = ordenar(&regla.participantes)?;

    // Division entera = truncar a centimos
    let truncadas = match regla.tipo {
        TipoRegla::Iguales => {
            let cantidad = participantes.len() as i128;
            vec![total / cantidad; participantes.len()]
        }
        TipoRegla::Porcentajes => {
            let porcentajes = valores(&participantes, "porcentaje")?;
            let suma = sumar(&porcentajes);
            if suma != CIEN_POR_CIENTO {
                return Err(porcentajes_no_suman(suma));
            }
            porcentajes
                .iter()
                .map(|porcentaje| total * porcentaje / CIEN_POR_CIENTO)
                .collect()
        }
        TipoRegla::Montos => {
            let montos = valores(&participantes, "monto")?;
            let suma = sumar(&montos);
            if suma != total {
                return Err(montos_no_suman(suma, total));
            }
            montos
        }
    };

    // Siempre menos de un centimo por participante
    let residuo = total - truncadas.iter().sum::<i128>();

    Ok(participantes
        .iter()
        .zip(truncadas)
        .enumerate()
        .map(|(posicion, (participante, truncada))| {
            let con_residuo = (posicion as i128) < residuo;
            Parte {
                usuario: participante.usuario.clone(),
                monto: Decimal::from_i128_with_scale(truncada + i128::from(con_residuo), 2),
                con_residuo,
            }
        })
        .collect())
}

fn total_en_centimos(monto: Decimal) -> Result<i128, ErrorDivision> {
    match centesimas(monto) {
        Some(total) if total > MAXIMO_CENTIMOS => Err(ErrorDivision::en_monto(
            "monto_invalido",
            "El monto no puede ser mayor que 999.999.999.999.999,99.",
        )),
        Some(total) if total > 0 => Ok(total),
        _ => Err(ErrorDivision::en_monto(
            "monto_invalido",
            "El monto debe ser mayor que 0 y tener como máximo dos decimales.",
        )),
    }
}

/// Valor en centesimas, si tiene hasta dos decimales.
fn centesimas(valor: Decimal) -> Option<i128> {
    let valor = valor.normalize();
    let faltantes = 2_u32.checked_sub(valor.scale())?;
    Some(valor.mantissa() * 10_i128.pow(faltantes))
}

fn ordenar(participantes: &[Participante]) -> Result<Vec<&Participante>, ErrorDivision> {
    if participantes.is_empty() {
        return Err(ErrorDivision::en_regla(
            "sin_participantes",
            "La división necesita al menos un participante.",
        ));
    }

    let mut ordenados: Vec<&Participante> = participantes.iter().collect();
    ordenados.sort_by(|a, b| a.usuario.cmp(&b.usuario));

    if let Some(par) = ordenados
        .windows(2)
        .find(|par| par[0].usuario == par[1].usuario)
    {
        return Err(ErrorDivision::en_regla(
            "participante_repetido",
            format!(
                "«{}» aparece más de una vez en la división.",
                par[0].usuario
            ),
        ));
    }
    Ok(ordenados)
}

/// Porcentaje o monto de cada participante, en centesimas.
fn valores(participantes: &[&Participante], nombre: &str) -> Result<Vec<i128>, ErrorDivision> {
    participantes
        .iter()
        .map(|participante| {
            let usuario = &participante.usuario;
            let valor = participante.valor.ok_or_else(|| {
                ErrorDivision::en_regla(
                    "valor_faltante",
                    format!("Falta el {nombre} de «{usuario}»."),
                )
            })?;
            centesimas(valor).filter(|valor| *valor > 0).ok_or_else(|| {
                ErrorDivision::en_regla(
                    "valor_invalido",
                    format!(
                        "El {nombre} de «{usuario}» debe ser mayor que 0 y tener como máximo dos decimales."
                    ),
                )
            })
        })
        .collect()
}

fn sumar(valores: &[i128]) -> i128 {
    valores
        .iter()
        .fold(0, |suma, valor| suma.saturating_add(*valor))
}

fn porcentajes_no_suman(suma: i128) -> ErrorDivision {
    let (palabra, diferencia) = diferencia(suma, CIEN_POR_CIENTO);
    ErrorDivision::en_regla(
        "porcentajes_no_suman",
        format!(
            "Los porcentajes suman {}; {palabra} {}",
            texto_porcentaje(suma),
            texto_porcentaje(diferencia)
        ),
    )
}

fn montos_no_suman(suma: i128, total: i128) -> ErrorDivision {
    let (palabra, diferencia) = diferencia(suma, total);
    ErrorDivision::en_regla(
        "montos_no_suman",
        format!(
            "Los montos suman {}; {palabra} {}",
            texto_monto(suma),
            texto_monto(diferencia)
        ),
    )
}

fn diferencia(suma: i128, esperado: i128) -> (&'static str, i128) {
    if suma < esperado {
        ("faltan", esperado - suma)
    } else {
        ("sobran", suma - esperado)
    }
}

/// 11800 -> "118,00"
fn texto_monto(centesimas: i128) -> String {
    format!("{},{:02}", centesimas / 100, centesimas % 100)
}

/// 9500 -> "95", 9950 -> "99,5"
fn texto_porcentaje(centesimas: i128) -> String {
    let (entero, decimales) = (centesimas / 100, centesimas % 100);
    match decimales {
        0 => entero.to_string(),
        d if d % 10 == 0 => format!("{entero},{}", d / 10),
        d => format!("{entero},{d:02}"),
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::TipoRegla::{Iguales, Montos, Porcentajes};
    use super::*;

    fn iguales(usuarios: &[&str]) -> Regla {
        Regla {
            tipo: Iguales,
            participantes: usuarios
                .iter()
                .map(|usuario| Participante {
                    usuario: usuario.to_string(),
                    valor: None,
                })
                .collect(),
        }
    }

    fn con_valores(tipo: TipoRegla, valores: &[(&str, Decimal)]) -> Regla {
        Regla {
            tipo,
            participantes: valores
                .iter()
                .map(|(usuario, valor)| Participante {
                    usuario: usuario.to_string(),
                    valor: Some(*valor),
                })
                .collect(),
        }
    }

    /// "ana 33.34*": el * marca el residuo
    fn resumen(partes: &[Parte]) -> Vec<String> {
        partes
            .iter()
            .map(|parte| {
                let marca = if parte.con_residuo { "*" } else { "" };
                format!("{} {}{marca}", parte.usuario, parte.monto)
            })
            .collect()
    }

    fn falla(monto: Decimal, regla: &Regla) -> [String; 3] {
        let error = dividir(monto, regla).unwrap_err();
        [
            error.codigo().into(),
            error.campo().into(),
            error.mensaje().into(),
        ]
    }

    #[test]
    fn iguales_da_el_residuo_por_orden_alfabetico() {
        let partes = dividir(dec!(100.00), &iguales(&["carla", "ana", "beto"])).unwrap();

        assert_eq!(
            resumen(&partes),
            ["ana 33.34*", "beto 33.33", "carla 33.33"]
        );
    }

    #[test]
    fn reparte_varios_centimos_de_residuo() {
        let tres = iguales(&["ana", "beto", "carla"]);

        let partes = dividir(dec!(0.05), &tres).unwrap();
        assert_eq!(resumen(&partes), ["ana 0.02*", "beto 0.02*", "carla 0.01"]);

        let partes = dividir(dec!(0.01), &tres).unwrap();
        assert_eq!(resumen(&partes), ["ana 0.01*", "beto 0.00", "carla 0.00"]);
    }

    #[test]
    fn excluir_a_alguien_es_no_marcarlo() {
        let partes = dividir(dec!(10.01), &iguales(&["carla", "ana"])).unwrap();

        assert_eq!(resumen(&partes), ["ana 5.01*", "carla 5.00"]);
    }

    #[test]
    fn iguales_ignora_el_valor() {
        let regla = con_valores(Iguales, &[("ana", dec!(90)), ("beto", dec!(10))]);

        let partes = dividir(dec!(10), &regla).unwrap();

        assert_eq!(resumen(&partes), ["ana 5.00", "beto 5.00"]);
    }

    #[test]
    fn porcentajes_truncan_y_reparten_el_residuo() {
        let regla = con_valores(
            Porcentajes,
            &[
                ("beto", dec!(12.5)),
                ("ana", dec!(37.5)),
                ("carla", dec!(50)),
            ],
        );

        // 0,37125 + 0,12375 + 0,495 -> 0,37 + 0,12 + 0,49 = 0,98
        let partes = dividir(dec!(0.99), &regla).unwrap();

        assert_eq!(resumen(&partes), ["ana 0.38*", "beto 0.12", "carla 0.49"]);
    }

    #[test]
    fn montos_fijos_no_tienen_residuo() {
        let regla = con_valores(
            Montos,
            &[
                ("carla", dec!(30)),
                ("ana", dec!(50.5)),
                ("beto", dec!(39.50)),
            ],
        );

        let partes = dividir(dec!(120), &regla).unwrap();

        assert_eq!(resumen(&partes), ["ana 50.50", "beto 39.50", "carla 30.00"]);
    }

    #[test]
    fn un_solo_participante_se_lleva_todo() {
        let reglas = [
            iguales(&["ana"]),
            con_valores(Porcentajes, &[("ana", dec!(100))]),
            con_valores(Montos, &[("ana", dec!(99.99))]),
        ];

        for regla in reglas {
            let partes = dividir(dec!(99.99), &regla).unwrap();
            assert_eq!(resumen(&partes), ["ana 99.99"], "{:?}", regla.tipo);
        }
    }

    #[test]
    fn divide_el_monto_maximo_sin_perder_centimos() {
        let maximo = dec!(999999999999999.99);

        let siete = iguales(&["ana", "beto", "carla", "dani", "eva", "fer", "gabo"]);
        let partes = dividir(maximo, &siete).unwrap();
        assert_eq!(
            resumen(&partes)[3..5],
            ["dani 142857142857142.86*", "eva 142857142857142.85"]
        );
        assert_eq!(
            partes.iter().map(|parte| parte.monto).sum::<Decimal>(),
            maximo
        );

        let porcentajes = con_valores(
            Porcentajes,
            &[
                ("ana", dec!(33.33)),
                ("beto", dec!(33.33)),
                ("carla", dec!(33.34)),
            ],
        );
        let partes = dividir(maximo, &porcentajes).unwrap();
        assert_eq!(
            resumen(&partes),
            [
                "ana 333300000000000.00*",
                "beto 333300000000000.00*",
                "carla 333399999999999.99"
            ]
        );
    }

    #[test]
    fn rechaza_un_monto_invalido() {
        let regla = iguales(&["ana"]);

        for monto in [dec!(0), dec!(-5.00), dec!(10.001)] {
            assert_eq!(
                falla(monto, &regla),
                [
                    "monto_invalido",
                    "monto",
                    "El monto debe ser mayor que 0 y tener como máximo dos decimales."
                ],
                "{monto}"
            );
        }
        assert_eq!(
            falla(dec!(1000000000000000.00), &regla)[2],
            "El monto no puede ser mayor que 999.999.999.999.999,99."
        );
        // Ceros de mas no cuentan como decimales
        assert!(dividir(dec!(10.000), &regla).is_ok());
    }

    #[test]
    fn rechaza_participantes_vacios_o_repetidos() {
        for tipo in [Iguales, Porcentajes, Montos] {
            let vacia = Regla {
                tipo,
                participantes: Vec::new(),
            };
            assert_eq!(
                falla(dec!(10), &vacia),
                [
                    "sin_participantes",
                    "regla",
                    "La división necesita al menos un participante."
                ]
            );
        }

        assert_eq!(
            falla(dec!(10), &iguales(&["beto", "ana", "beto"])),
            [
                "participante_repetido",
                "regla",
                "«beto» aparece más de una vez en la división."
            ]
        );
    }

    #[test]
    fn rechaza_valores_faltantes() {
        let mut regla = con_valores(Porcentajes, &[("ana", dec!(100)), ("beto", dec!(0))]);
        regla.participantes[1].valor = None;

        assert_eq!(
            falla(dec!(10), &regla),
            ["valor_faltante", "regla", "Falta el porcentaje de «beto»."]
        );
        regla.tipo = Montos;
        assert_eq!(falla(dec!(10), &regla)[2], "Falta el monto de «beto».");
    }

    #[test]
    fn rechaza_valores_invalidos() {
        for valor in [dec!(0), dec!(-10), dec!(33.333)] {
            let mut regla = con_valores(Porcentajes, &[("ana", valor), ("beto", dec!(100))]);
            assert_eq!(
                falla(dec!(10), &regla),
                [
                    "valor_invalido",
                    "regla",
                    "El porcentaje de «ana» debe ser mayor que 0 y tener como máximo dos decimales."
                ],
                "{valor}"
            );

            regla.tipo = Montos;
            assert_eq!(
                falla(dec!(10), &regla)[2],
                "El monto de «ana» debe ser mayor que 0 y tener como máximo dos decimales."
            );
        }
    }

    #[test]
    fn porcentajes_que_no_suman_dicen_la_diferencia() {
        let casos = [
            (dec!(45), "Los porcentajes suman 95; faltan 5"),
            (dec!(55), "Los porcentajes suman 105; sobran 5"),
            (dec!(49.5), "Los porcentajes suman 99,5; faltan 0,5"),
            (dec!(49.99), "Los porcentajes suman 99,99; faltan 0,01"),
        ];

        for (porcentaje_ana, mensaje) in casos {
            let regla = con_valores(Porcentajes, &[("ana", porcentaje_ana), ("beto", dec!(50))]);
            assert_eq!(
                falla(dec!(10), &regla),
                ["porcentajes_no_suman", "regla", mensaje]
            );
        }
    }

    #[test]
    fn montos_que_no_suman_dicen_la_diferencia() {
        let casos = [
            (dec!(68), "Los montos suman 118,00; faltan 2,00"),
            (dec!(75.5), "Los montos suman 125,50; sobran 5,50"),
            (dec!(69.99), "Los montos suman 119,99; faltan 0,01"),
        ];

        for (monto_ana, mensaje) in casos {
            let regla = con_valores(Montos, &[("ana", monto_ana), ("beto", dec!(50))]);
            assert_eq!(
                falla(dec!(120), &regla),
                ["montos_no_suman", "regla", mensaje]
            );
        }
    }

    #[test]
    fn el_error_se_muestra_con_su_mensaje() {
        let error = dividir(dec!(0), &iguales(&["ana"])).unwrap_err();

        assert_eq!(error.to_string(), error.mensaje());
    }
}
