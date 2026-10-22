use std::fmt::Debug;

use aplicacion::fakes::AlmacenEventosMemoria;
use aplicacion::puertos::{AlmacenEventos, DatosEvento, EventoLibro};
use dominio::libro::{CuentaCreada, TipoCuenta};
use tempfile::tempdir;

use crate::sqlite_eventos::{AlmacenEventosSqlite, ruta_base_datos};

fn evento(id: &str, cuenta_id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:00:00Z".to_string(),
        dispositivo_origen: format!("dispositivo-{cuenta_id}"),
        datos: DatosEvento::CuentaCreada(CuentaCreada {
            cuenta_id: cuenta_id.to_string(),
            nombre: format!("Cuenta {cuenta_id}"),
            tipo: TipoCuenta::Banco,
            moneda: "USD".to_string(),
            saldo_inicial: "123.45".to_string(),
        }),
    }
}

fn verificar_contrato<T>(mut crear_almacen: impl FnMut() -> T)
where
    T: AlmacenEventos,
    T::Error: Debug,
{
    let almacen = crear_almacen();
    assert!(
        AlmacenEventos::listar(&almacen)
            .expect("listar un almacén vacío debe funcionar")
            .is_empty()
    );

    let mut almacen = crear_almacen();
    let guardado = evento("evento-1", "cuenta-1");
    AlmacenEventos::guardar(&mut almacen, guardado.clone())
        .expect("guardar un evento debe funcionar");
    assert_eq!(
        AlmacenEventos::listar(&almacen).expect("listar eventos debe funcionar"),
        vec![guardado]
    );

    let mut almacen = crear_almacen();
    let primero = evento("evento-1", "cuenta-1");
    let segundo = evento("evento-2", "cuenta-2");
    AlmacenEventos::guardar(&mut almacen, primero.clone())
        .expect("guardar el primer evento debe funcionar");
    AlmacenEventos::guardar(&mut almacen, segundo.clone())
        .expect("guardar el segundo evento debe funcionar");
    assert_eq!(
        AlmacenEventos::listar(&almacen).expect("listar eventos debe funcionar"),
        vec![primero, segundo]
    );

    let mut almacen = crear_almacen();
    let guardado = evento("evento-1", "cuenta-1");
    AlmacenEventos::guardar(&mut almacen, guardado.clone())
        .expect("guardar el evento por primera vez debe funcionar");
    AlmacenEventos::guardar(&mut almacen, guardado.clone())
        .expect("guardar el mismo evento nuevamente debe funcionar");
    assert_eq!(
        AlmacenEventos::listar(&almacen).expect("listar eventos debe funcionar"),
        vec![guardado]
    );
}

#[test]
fn almacen_eventos_memoria_cumple_el_contrato() {
    verificar_contrato(AlmacenEventosMemoria::nuevo);
}

#[test]
fn almacen_eventos_sqlite_cumple_el_contrato() {
    verificar_contrato(|| {
        AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir SQLite en memoria")
    });
}

#[test]
fn almacen_eventos_sqlite_persiste_eventos_tras_cerrar_y_reabrir() {
    let directorio = tempdir().expect("no se pudo crear directorio temporal");
    let ruta = ruta_base_datos(directorio.path()).expect("no se pudo preparar la ruta");
    let esperados = vec![
        evento("evento-1", "cuenta-1"),
        evento("evento-2", "cuenta-2"),
    ];

    {
        let mut almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir SQLite");
        for evento in esperados.iter().cloned() {
            AlmacenEventos::guardar(&mut almacen, evento).expect("no se pudo guardar el evento");
        }
    }

    let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo reabrir SQLite");
    let recuperados =
        AlmacenEventos::listar(&almacen).expect("no se pudieron recuperar los eventos");

    assert_eq!(recuperados, esperados);
}
