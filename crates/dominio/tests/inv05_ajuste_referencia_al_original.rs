// INV-05 (interpretación propia, sin el texto exacto de la especificación
// de Entrega 3 a mano): un ajuste siempre referencia a un movimiento
// original real (nunca a otro ajuste), conserva su cuenta/categoría/tipo, y
// la diferencia que guarda, sumada al original, reproduce exactamente el
// monto corregido.

use dominio::cambio::{Moneda, catalogo_de_fabrica};
use dominio::libro::{
    Categoria, Cuenta, IdCategoria, IdCuenta, IdMovimiento, Movimiento, TipoCuenta, TipoMovimiento,
};

fn usd() -> Moneda {
    catalogo_de_fabrica()
        .into_iter()
        .find(|m| m.codigo() == "USD")
        .unwrap()
}

fn cuenta() -> Cuenta {
    Cuenta::crear(
        IdCuenta::nuevo("c-1"),
        "Efectivo",
        TipoCuenta::Efectivo,
        &usd(),
        "0",
    )
    .unwrap()
}

fn movimiento(tipo: TipoMovimiento, monto: &str) -> Movimiento {
    let categoria = Categoria::crear(IdCategoria::nuevo("cat-1"), "Cat", tipo).unwrap();
    Movimiento::registrar(
        IdMovimiento::nuevo("mov-1"),
        &cuenta(),
        &categoria,
        tipo,
        monto,
        "2026-10-20",
        "2026-10-22",
    )
    .unwrap()
}

#[test]
fn el_ajuste_referencia_al_id_del_movimiento_original() {
    let original = movimiento(TipoMovimiento::Gasto, "100.00");

    let ajuste = original
        .corregir(IdMovimiento::nuevo("mov-2"), "85.00", &usd(), "2026-10-22")
        .unwrap();

    assert_eq!(ajuste.ajusta_a(), Some(original.id()));
}

#[test]
fn el_ajuste_conserva_cuenta_categoria_y_tipo_del_original() {
    let original = movimiento(TipoMovimiento::Ingreso, "100.00");

    let ajuste = original
        .corregir(IdMovimiento::nuevo("mov-2"), "120.00", &usd(), "2026-10-22")
        .unwrap();

    assert_eq!(ajuste.cuenta_id(), original.cuenta_id());
    assert_eq!(ajuste.categoria_id(), original.categoria_id());
    assert_eq!(ajuste.tipo(), original.tipo());
}

#[test]
fn un_ajuste_nunca_puede_referenciar_a_otro_ajuste() {
    let original = movimiento(TipoMovimiento::Gasto, "100.00");
    let primer_ajuste = original
        .corregir(IdMovimiento::nuevo("mov-2"), "85.00", &usd(), "2026-10-22")
        .unwrap();

    let resultado =
        primer_ajuste.corregir(IdMovimiento::nuevo("mov-3"), "90.00", &usd(), "2026-10-22");

    assert!(resultado.is_err());
}

#[test]
fn el_original_mas_su_ajuste_reproducen_exactamente_el_monto_corregido() {
    for (original_texto, corregido_texto) in
        [("100.00", "85.00"), ("50.00", "50.00"), ("10.00", "10.01")]
    {
        let original = movimiento(TipoMovimiento::Gasto, original_texto);
        let ajuste = original
            .corregir(
                IdMovimiento::nuevo("mov-2"),
                corregido_texto,
                &usd(),
                "2026-10-22",
            )
            .unwrap();

        let total = original.monto().sumar(ajuste.monto()).unwrap();

        assert_eq!(total.cantidad().to_string(), corregido_texto);
    }
}
