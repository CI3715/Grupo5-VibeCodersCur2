use dominio::cambio::catalogo_de_fabrica;
use dominio::libro::*;

#[test]
fn test_ejemplo_contable_seccion_2_2() {
    let catalogo = catalogo_de_fabrica();
    let usd = buscar_moneda(&catalogo, "USD").unwrap();
    let cuenta = Cuenta::crear(
        IdCuenta::nuevo("cuenta-1"),
        "Billetera dólares",
        TipoCuenta::Efectivo,
        &usd,
        "1000",
    )
    .unwrap();

    let hoy = Fecha::desde_texto("2026-10-20").unwrap();
    let salario = Movimiento::registrar(
        IdMovimiento::nuevo("movimiento-salario"),
        &cuenta,
        TipoMovimiento::Ingreso,
        "800",
        "2026-10-20",
        &Categoria::nueva(
            IdCategoria::nuevo("categoria-salario"),
            "Salario",
            TipoMovimiento::Ingreso,
        ),
        hoy,
    )
    .unwrap();
    let gasto = Movimiento::registrar(
        IdMovimiento::nuevo("movimiento-alimentacion"),
        &cuenta,
        TipoMovimiento::Gasto,
        "500",
        "2026-10-20",
        &Categoria::nueva(
            IdCategoria::nuevo("categoria-alimentacion"),
            "Alimentación",
            TipoMovimiento::Gasto,
        ),
        hoy,
    )
    .unwrap();

    let ajuste = Ajuste::por_diferencia(
        IdMovimiento::nuevo("ajuste-alimentacion"),
        &gasto,
        &[],
        "50",
    )
    .unwrap();
    let movimientos = [salario, gasto.clone()];
    let ajustes = [ajuste];

    let saldo = calcular_saldo(&cuenta, &movimientos, &ajustes).unwrap();

    assert_eq!(saldo.saldo.cantidad().to_string(), "1750.00");
    assert_eq!(gasto.monto().cantidad().to_string(), "500.00");
    assert_eq!(ajustes[0].diferencia().cantidad().to_string(), "450.00");
    assert_eq!(ajustes[0].original_id(), gasto.id());
    assert!(
        movimientos
            .iter()
            .any(|movimiento| movimiento.id() == gasto.id())
    );
}
