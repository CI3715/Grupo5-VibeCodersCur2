// INV-05: el saldo de una cuenta es siempre exactamente la suma de sus
// movimientos, incluidos los ajustes (RF-LIB-09).

use dominio::cambio::catalogo_de_fabrica;
use dominio::libro::*;
use proptest::prelude::*;
use rust_decimal::Decimal;

fn cuenta(id: &str, saldo_inicial: &str) -> Cuenta {
    Cuenta::crear(
        IdCuenta::nuevo(id),
        "Banco",
        TipoCuenta::Banco,
        &buscar_moneda(&catalogo_de_fabrica(), "USD").unwrap(),
        saldo_inicial,
    )
    .unwrap()
}

fn registrar(cuenta: &Cuenta, id: &str, tipo: TipoMovimiento, monto: &str) -> Movimiento {
    Movimiento::registrar(
        IdMovimiento::nuevo(id),
        cuenta,
        tipo,
        monto,
        "2026-10-15",
        &Categoria::nueva(IdCategoria::nuevo("cat"), "Varios", tipo),
        Fecha::desde_texto("2026-10-20").unwrap(),
    )
    .unwrap()
}

fn saldo(cuenta: &Cuenta, movimientos: &[Movimiento], ajustes: &[Ajuste]) -> String {
    calcular_saldo(cuenta, movimientos, ajustes)
        .unwrap()
        .saldo
        .cantidad()
        .to_string()
}

#[test]
fn el_saldo_es_el_inicial_mas_ingresos_menos_gastos_mas_ajustes() {
    let c = cuenta("c-1", "1000");
    let movimientos = [
        registrar(&c, "m-1", TipoMovimiento::Ingreso, "500"),
        registrar(&c, "m-2", TipoMovimiento::Gasto, "200"),
        registrar(&c, "m-3", TipoMovimiento::Gasto, "50.25"),
    ];
    let ajuste =
        Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &movimientos[1], &[], "150").unwrap();

    // 1000 + 500 - 200 - 50.25 + 50
    assert_eq!(saldo(&c, &movimientos, &[ajuste]), "1299.75");
}

#[test]
fn corregir_un_gasto_deja_el_mismo_saldo_que_registrarlo_bien() {
    // ESC-02: se registra 100 por error en lugar de 80 y se corrige
    let con_error = cuenta("c-1", "1000");
    let gasto = registrar(&con_error, "m-1", TipoMovimiento::Gasto, "100");
    let ajuste = Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &gasto, &[], "80").unwrap();

    let bien = cuenta("c-2", "1000");
    let gasto_bien = registrar(&bien, "m-2", TipoMovimiento::Gasto, "80");

    assert_eq!(saldo(&con_error, &[gasto], &[ajuste]), "920.00");
    assert_eq!(saldo(&bien, &[gasto_bien], &[]), "920.00");
}

#[test]
fn el_orden_de_los_movimientos_no_cambia_el_saldo() {
    let c = cuenta("c-1", "0");
    let mut movimientos = vec![
        registrar(&c, "m-1", TipoMovimiento::Ingreso, "10.10"),
        registrar(&c, "m-2", TipoMovimiento::Gasto, "3.33"),
        registrar(&c, "m-3", TipoMovimiento::Ingreso, "0.01"),
    ];
    let en_orden = saldo(&c, &movimientos, &[]);

    movimientos.reverse();

    assert_eq!(saldo(&c, &movimientos, &[]), en_orden);
}

// Cada caso: (es ingreso, centimos, correccion opcional en centimos)
fn movimientos() -> impl Strategy<Value = Vec<(bool, i64, Option<i64>)>> {
    prop::collection::vec(
        (
            any::<bool>(),
            1..1_000_000_000_i64,
            prop::option::of(1..1_000_000_000_i64),
        ),
        0..20,
    )
}

fn texto_centimos(centimos: i64) -> String {
    Decimal::new(centimos, 2).to_string()
}

proptest! {
    #[test]
    fn el_saldo_coincide_con_la_suma_exacta_en_centimos(casos in movimientos()) {
        let c = cuenta("c-1", "1000");
        let mut registrados = Vec::new();
        let mut ajustes = Vec::new();
        let mut esperado: i64 = 100_000;

        for (i, (es_ingreso, centimos, correccion)) in casos.into_iter().enumerate() {
            let tipo = if es_ingreso { TipoMovimiento::Ingreso } else { TipoMovimiento::Gasto };
            let movimiento = registrar(&c, &format!("m-{i}"), tipo, &texto_centimos(centimos));

            let mut vigente = centimos;
            if let Some(nuevo) = correccion.filter(|nuevo| *nuevo != centimos) {
                let ajuste = Ajuste::por_diferencia(
                    IdMovimiento::nuevo(&format!("a-{i}")),
                    &movimiento,
                    &ajustes,
                    &texto_centimos(nuevo),
                )
                .unwrap();
                ajustes.push(ajuste);
                vigente = nuevo;
            }

            esperado += if es_ingreso { vigente } else { -vigente };
            registrados.push(movimiento);
        }

        let composicion = calcular_saldo(&c, &registrados, &ajustes).unwrap();
        let suma_partes = composicion.saldo_inicial.cantidad() + composicion.ingresos.cantidad()
            - composicion.gastos.cantidad()
            + composicion.ajustes.cantidad();

        prop_assert_eq!(composicion.saldo.cantidad(), Decimal::new(esperado, 2));
        prop_assert_eq!(composicion.saldo.cantidad(), suma_partes);
    }
}
