// INV-04: un movimiento registrado es inmutable. Toda correccion es un
// movimiento nuevo que referencia al original.
// Que no compile modificarlo lo prueban los compile_fail de Movimiento y Ajuste (cargo test --doc).

use dominio::cambio::catalogo_de_fabrica;
use dominio::libro::*;

fn cuenta() -> Cuenta {
    Cuenta::crear(
        IdCuenta::nuevo("c-1"),
        "Banco",
        TipoCuenta::Banco,
        &buscar_moneda(&catalogo_de_fabrica(), "USD").unwrap(),
        "1000",
    )
    .unwrap()
}

fn gasto(monto: &str) -> Movimiento {
    Movimiento::registrar(
        IdMovimiento::nuevo("m-1"),
        &cuenta(),
        TipoMovimiento::Gasto,
        monto,
        "2026-10-15",
        &Categoria::nueva(IdCategoria::nuevo("cat"), "Comida", TipoMovimiento::Gasto),
        Fecha::desde_texto("2026-10-20").unwrap(),
    )
    .unwrap()
}

#[test]
fn corregir_no_modifica_el_original() {
    let original = gasto("100");
    let antes = original.clone();
    let evento_antes = original.evento_registro();

    Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &original, &[], "80").unwrap();

    assert_eq!(original, antes);
    assert_eq!(original.evento_registro(), evento_antes);
}

#[test]
fn la_correccion_es_un_movimiento_nuevo_que_referencia_al_original() {
    let original = gasto("100");

    let ajuste = Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &original, &[], "80").unwrap();
    let evento = ajuste.evento_correccion();

    assert_ne!(ajuste.id(), original.id());
    assert_eq!(ajuste.original_id(), original.id());
    assert_eq!(evento.movimiento_id, "m-1");
    assert_eq!(evento.ajuste_id, "a-1");
}

#[test]
fn corregir_varias_veces_agrega_ajustes_y_conserva_el_original() {
    let original = gasto("100");
    let antes = original.clone();

    let primero = Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &original, &[], "80").unwrap();
    let segundo = Ajuste::por_diferencia(
        IdMovimiento::nuevo("a-2"),
        &original,
        std::slice::from_ref(&primero),
        "90",
    )
    .unwrap();

    assert_eq!(original, antes);
    assert_eq!(primero.original_id(), original.id());
    assert_eq!(segundo.original_id(), original.id());
    assert_ne!(primero.id(), segundo.id());
}
