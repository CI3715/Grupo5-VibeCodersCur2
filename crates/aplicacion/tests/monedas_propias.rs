// Una moneda propia sirve en toda la app: se lista, se le abre una cuenta, la
// cuenta aparece en el listado y sus movimientos usan sus decimales.

use aplicacion::casos_uso::*;
use aplicacion::fakes::{
    AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
};

fn ids(lista: &[&str]) -> GeneradorIdsFalso {
    GeneradorIdsFalso::nuevo(lista.iter().map(|id| id.to_string()).collect())
}

fn gasto(monto: &str) -> SolicitudRegistrarMovimiento {
    SolicitudRegistrarMovimiento {
        cuenta_id: "cuenta-clp".to_string(),
        tipo: "gasto".to_string(),
        monto: monto.to_string(),
        fecha: "2026-10-27".to_string(),
        categoria_id: "cat-alimentacion".to_string(),
        nota: None,
    }
}

#[test]
fn una_cuenta_en_moneda_propia_funciona_como_cualquier_otra() {
    let mut almacen = AlmacenEventosMemoria::nuevo();
    let reloj = RelojFalso::nuevo("2026-10-28T12:00:00Z");
    let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

    // Peso chileno, sin decimales
    CrearMoneda::nuevo(&mut almacen, &reloj, &ids(&["e-moneda"]), &dispositivo)
        .ejecutar(SolicitudCrearMoneda {
            codigo: "CLP".to_string(),
            nombre: "Peso chileno".to_string(),
            simbolo: "$".to_string(),
            decimales: 0,
        })
        .unwrap();

    let monedas = ListarMonedas::nuevo(&almacen).ejecutar().unwrap();
    assert!(monedas.iter().any(|m| m.codigo == "CLP"));

    let cuenta = CrearCuenta::nuevo(
        &mut almacen,
        &reloj,
        &ids(&["cuenta-clp", "e-cuenta"]),
        &dispositivo,
    )
    .ejecutar(SolicitudCrearCuenta {
        nombre: "Efectivo pesos".to_string(),
        tipo: "efectivo".to_string(),
        moneda: "clp".to_string(),
        saldo_inicial: "1000".to_string(),
    })
    .unwrap();
    assert_eq!(cuenta.moneda().codigo(), "CLP");

    let listado = ListarCuentas::nuevo(&almacen).ejecutar().unwrap();
    assert_eq!(listado.cuentas.len(), 1);
    assert_eq!(listado.cuentas[0].moneda, "CLP");
    assert_eq!(listado.cuentas[0].saldo, "1000");
    assert_eq!(listado.subtotales[0].total, "1000");

    // Sin decimales: 10.5 no es un monto valido en CLP
    let con_decimales = RegistrarMovimiento::nuevo(
        &mut almacen,
        &reloj,
        &ids(&["mov-1", "e-mov-1"]),
        &dispositivo,
    )
    .ejecutar(gasto("10.5"));
    assert_eq!(
        con_decimales.unwrap_err().campo(),
        Some("monto"),
        "CLP no admite decimales"
    );

    RegistrarMovimiento::nuevo(
        &mut almacen,
        &reloj,
        &ids(&["mov-2", "e-mov-2"]),
        &dispositivo,
    )
    .ejecutar(gasto("250"))
    .unwrap();

    let detalle = DetalleCuenta::nuevo(&almacen)
        .ejecutar("cuenta-clp")
        .unwrap();
    assert_eq!(detalle.saldo_actual, "750");
    assert_eq!(detalle.movimientos.len(), 1);
}
