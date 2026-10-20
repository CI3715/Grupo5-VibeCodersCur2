// INV-01: todo monto tiene una moneda. No existe una cantidad de dinero sin
// moneda asociada.
//
// Que no se pueda construir un `Monto` sin moneda, ni cambiársela, lo
// comprueban los ejemplos `compile_fail` de la documentación de `Monto`
// (`cargo test --doc`). Aquí se comprueba que ninguna operación la pierde.

use dominio::cambio::{ErrorMonto, Moneda, Monto, catalogo_de_fabrica};
use rust_decimal_macros::dec;

fn moneda(codigo: &str) -> Moneda {
    catalogo_de_fabrica()
        .into_iter()
        .find(|m| m.codigo() == codigo)
        .unwrap()
}

#[test]
fn cada_forma_de_crear_un_monto_conserva_su_moneda() {
    let ves = moneda("VES");

    let creados = [
        Monto::nuevo(dec!(1250.50), &ves).unwrap(),
        Monto::desde_texto("1250.50", &ves).unwrap(),
        Monto::cero(&ves),
    ];

    for monto in creados {
        assert_eq!(monto.moneda(), &ves);
    }
}

#[test]
fn sumar_conserva_la_moneda() {
    let eur = moneda("EUR");
    let a = Monto::desde_texto("10.00", &eur).unwrap();
    let b = Monto::desde_texto("5.50", &eur).unwrap();

    assert_eq!(a.sumar(&b).unwrap().moneda(), &eur);
}

#[test]
fn montos_de_monedas_distintas_no_se_mezclan() {
    let en_usd = Monto::desde_texto("100", &moneda("USD")).unwrap();
    let en_ves = Monto::desde_texto("100", &moneda("VES")).unwrap();

    assert_eq!(
        en_usd.sumar(&en_ves),
        Err(ErrorMonto::MonedasDistintas {
            a: "USD".to_string(),
            b: "VES".to_string(),
        })
    );
}

#[test]
fn la_misma_cantidad_en_otra_moneda_es_otro_monto() {
    let en_usd = Monto::desde_texto("100", &moneda("USD")).unwrap();
    let en_usdt = Monto::desde_texto("100", &moneda("USDT")).unwrap();

    assert_eq!(en_usd.cantidad(), en_usdt.cantidad());
    assert_ne!(en_usd, en_usdt);
}
