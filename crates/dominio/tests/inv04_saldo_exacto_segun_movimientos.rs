// INV-04 (interpretación propia, sin el texto exacto de la especificación
// de Entrega 3 a mano): el saldo actual de una cuenta es exactamente su
// saldo inicial más los ingresos y menos los gastos, con decimal exacto
// (sin arrastrar error de coma flotante), igual que INV-03 pero aplicado al
// saldo con movimientos en vez de a un monto suelto.

use dominio::cambio::{Moneda, catalogo_de_fabrica};
use dominio::libro::{
    Categoria, Cuenta, IdCategoria, IdCuenta, IdMovimiento, Movimiento, TipoCuenta, TipoMovimiento,
    calcular_saldo,
};

fn usd() -> Moneda {
    catalogo_de_fabrica()
        .into_iter()
        .find(|m| m.codigo() == "USD")
        .unwrap()
}

fn cuenta(saldo_inicial: &str) -> Cuenta {
    Cuenta::crear(
        IdCuenta::nuevo("c-1"),
        "Efectivo",
        TipoCuenta::Efectivo,
        &usd(),
        saldo_inicial,
    )
    .unwrap()
}

fn movimiento(id: &str, tipo: TipoMovimiento, monto: &str) -> Movimiento {
    let categoria = Categoria::crear(IdCategoria::nuevo("cat-1"), "Cat", tipo).unwrap();
    Movimiento::registrar(
        IdMovimiento::nuevo(id),
        &cuenta("0"),
        &categoria,
        tipo,
        monto,
        "2026-10-20",
        "2026-10-22",
    )
    .unwrap()
}

#[test]
fn sumar_un_centimo_cien_veces_a_un_saldo_da_exactamente_un_dolar_mas() {
    let cuenta = cuenta("0.00");
    let movimientos: Vec<Movimiento> = (0..100)
        .map(|i| movimiento(&format!("mov-{i}"), TipoMovimiento::Ingreso, "0.01"))
        .collect();

    let composicion = calcular_saldo(&cuenta, &movimientos).unwrap();

    assert_eq!(composicion.saldo_actual.cantidad().to_string(), "1.00");
}

#[test]
fn el_saldo_es_la_suma_exacta_de_inicial_ingresos_y_gastos() {
    let cuenta = cuenta("1000.00");
    let movimientos = vec![
        movimiento("mov-1", TipoMovimiento::Ingreso, "250.33"),
        movimiento("mov-2", TipoMovimiento::Gasto, "99.99"),
        movimiento("mov-3", TipoMovimiento::Gasto, "0.34"),
    ];

    let composicion = calcular_saldo(&cuenta, &movimientos).unwrap();

    // 1000.00 + 250.33 - 99.99 - 0.34 = 1150.00, calculado a mano para
    // comparar contra el resultado exacto, sin pasar por coma flotante.
    assert_eq!(composicion.saldo_actual.cantidad().to_string(), "1150.00");
}

#[test]
fn un_ajuste_reproduce_el_monto_corregido_exacto_en_el_saldo() {
    let cuenta = cuenta("0.00");
    let original = movimiento("mov-1", TipoMovimiento::Gasto, "33.33");
    let ajuste = original
        .corregir(IdMovimiento::nuevo("mov-2"), "33.34", &usd(), "2026-10-22")
        .unwrap();

    let composicion = calcular_saldo(&cuenta, &[original, ajuste]).unwrap();

    assert_eq!(composicion.saldo_actual.cantidad().to_string(), "-33.34");
}
