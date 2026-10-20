//! INV-03: la aritmética monetaria es decimal exacta con el número de
//! decimales de cada moneda. No se usa coma flotante binaria en ningún
//! cálculo de dinero (RNF-08).

use std::fs;
use std::path::Path;

use dominio::cambio::{ErrorMonto, Moneda, Monto, catalogo_de_fabrica};
use proptest::prelude::*;
use rust_decimal::Decimal;

fn usd() -> Moneda {
    catalogo_de_fabrica()
        .into_iter()
        .find(|m| m.codigo() == "USD")
        .unwrap()
}

fn en_usd(texto: &str) -> Monto {
    Monto::desde_texto(texto, &usd()).unwrap()
}

#[test]
fn diez_centimos_mas_veinte_son_exactamente_treinta() {
    // Con coma flotante binaria, 0.1 + 0.2 da 0.30000000000000004.
    let suma = en_usd("0.10").sumar(&en_usd("0.20")).unwrap();

    assert_eq!(suma, en_usd("0.30"));
}

#[test]
fn sumar_un_centimo_cien_veces_da_exactamente_un_dolar() {
    let centimo = en_usd("0.01");

    let total = (0..100).fold(Monto::cero(&usd()), |total, _| {
        total.sumar(&centimo).unwrap()
    });

    assert_eq!(total, en_usd("1.00"));
}

#[test]
fn la_cantidad_siempre_tiene_los_decimales_de_su_moneda() {
    let sin_decimales = Moneda::nueva("JPY", "Yen", "¥", 0).unwrap();
    let ocho_decimales = Moneda::nueva("BTC", "Bitcoin", "₿", 8).unwrap();

    let texto = |cantidad: &str, moneda: &Moneda| {
        Monto::desde_texto(cantidad, moneda)
            .unwrap()
            .cantidad()
            .to_string()
    };

    assert_eq!(texto("1250.5", &usd()), "1250.50");
    assert_eq!(texto("1250", &sin_decimales), "1250");
    assert_eq!(texto("0.5", &ocho_decimales), "0.50000000");
}

#[test]
fn rechaza_decimales_de_mas_en_lugar_de_redondear() {
    let sin_decimales = Moneda::nueva("JPY", "Yen", "¥", 0).unwrap();

    assert_eq!(
        Monto::desde_texto("10.005", &usd()),
        Err(ErrorMonto::DemasiadosDecimales {
            moneda: "USD".to_string(),
            maximo: 2,
        })
    );
    assert_eq!(
        Monto::nuevo(Decimal::new(105, 1), &sin_decimales),
        Err(ErrorMonto::DemasiadosDecimales {
            moneda: "JPY".to_string(),
            maximo: 0,
        })
    );
}

// Montos en céntimos, en un rango amplio pero lejos del límite de Decimal.
fn centimos() -> impl Strategy<Value = i64> {
    -1_000_000_000_000_000_i64..1_000_000_000_000_000
}

fn desde_centimos(centimos: i64) -> Monto {
    Monto::nuevo(Decimal::new(centimos, 2), &usd()).unwrap()
}

proptest! {
    #[test]
    fn sumar_coincide_con_la_suma_exacta_en_centimos(a in centimos(), b in centimos()) {
        let suma = desde_centimos(a).sumar(&desde_centimos(b)).unwrap();

        prop_assert_eq!(suma, desde_centimos(a + b));
    }

    #[test]
    fn sumar_es_conmutativo(a in centimos(), b in centimos()) {
        let (a, b) = (desde_centimos(a), desde_centimos(b));

        prop_assert_eq!(a.sumar(&b).unwrap(), b.sumar(&a).unwrap());
    }

    #[test]
    fn sumar_es_asociativo(a in centimos(), b in centimos(), c in centimos()) {
        let (a, b, c) = (desde_centimos(a), desde_centimos(b), desde_centimos(c));

        prop_assert_eq!(
            a.sumar(&b).unwrap().sumar(&c).unwrap(),
            a.sumar(&b.sumar(&c).unwrap()).unwrap()
        );
    }

    #[test]
    fn el_texto_de_un_monto_se_lee_como_el_mismo_monto(a in centimos()) {
        let monto = desde_centimos(a);
        let texto = monto.cantidad().to_string();

        prop_assert_eq!(texto.split_once('.').map(|(_, f)| f.len()), Some(2));
        prop_assert_eq!(Monto::desde_texto(&texto, &usd()).unwrap(), monto);
    }

    #[test]
    fn un_tercer_decimal_distinto_de_cero_siempre_se_rechaza(a in centimos(), extra in 1..10_i64) {
        let texto = format!("{}{}", desde_centimos(a).cantidad(), extra);

        let rechazado = matches!(
            Monto::desde_texto(&texto, &usd()),
            Err(ErrorMonto::DemasiadosDecimales { .. })
        );

        prop_assert!(rechazado, "debería rechazar {}", texto);
    }
}

/// Fitness function de RNF-08: falla si aparece un tipo de coma flotante
/// (o una conversión desde o hacia uno) en el código del dominio.
#[test]
fn el_dominio_no_usa_coma_flotante() {
    let mut hallazgos = Vec::new();
    revisar(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut hallazgos,
    );

    assert!(
        hallazgos.is_empty(),
        "el dominio no puede usar coma flotante:\n{}",
        hallazgos.join("\n")
    );
}

fn revisar(carpeta: &Path, hallazgos: &mut Vec<String>) {
    for entrada in fs::read_dir(carpeta).unwrap() {
        let ruta = entrada.unwrap().path();
        if ruta.is_dir() {
            revisar(&ruta, hallazgos);
        } else if ruta.extension().is_some_and(|ext| ext == "rs") {
            let codigo = fs::read_to_string(&ruta).unwrap();
            for (numero, linea) in codigo.lines().enumerate() {
                let usa_flotante = linea
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .any(|palabra| palabra.contains("f32") || palabra.contains("f64"));
                if usa_flotante {
                    hallazgos.push(format!(
                        "{}:{}: {}",
                        ruta.display(),
                        numero + 1,
                        linea.trim()
                    ));
                }
            }
        }
    }
}
