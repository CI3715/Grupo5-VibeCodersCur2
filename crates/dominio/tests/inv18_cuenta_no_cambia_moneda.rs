// INV-18: una cuenta no cambia de moneda despues de creada.
// Que no compile cambiarla lo prueban los compile_fail de `Cuenta` (cargo test --doc).

use dominio::cambio::{Moneda, catalogo_de_fabrica};
use dominio::libro::{Cuenta, IdCuenta, TipoCuenta, buscar_moneda};

fn moneda(codigo: &str) -> Moneda {
    buscar_moneda(&catalogo_de_fabrica(), codigo).unwrap()
}

fn cuenta_en(codigo: &str) -> Cuenta {
    Cuenta::crear(
        IdCuenta::nuevo("c-1"),
        "Ahorros",
        TipoCuenta::Banco,
        &moneda(codigo),
        "500",
    )
    .unwrap()
}

#[test]
fn la_cuenta_queda_en_la_moneda_elegida_al_crearla() {
    let cuenta = cuenta_en("EUR");

    assert_eq!(cuenta.moneda(), &moneda("EUR"));
    assert_eq!(cuenta.saldo_inicial().moneda(), &moneda("EUR"));
    assert_eq!(cuenta.saldo().moneda(), &moneda("EUR"));
}

#[test]
fn reconstruir_desde_el_evento_conserva_la_moneda() {
    let cuenta = cuenta_en("USDT");

    let evento = cuenta.evento_creacion();
    let reconstruida = Cuenta::desde_evento(&evento, &catalogo_de_fabrica()).unwrap();

    assert_eq!(evento.moneda, "USDT");
    assert_eq!(reconstruida.moneda(), &moneda("USDT"));
}

#[test]
fn copiar_la_cuenta_no_cambia_su_moneda() {
    let cuenta = cuenta_en("VES");
    let copia = cuenta.clone();

    assert_eq!(copia.moneda(), cuenta.moneda());
}
