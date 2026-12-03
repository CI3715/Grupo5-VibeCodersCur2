use std::fmt::Debug;

use aplicacion::casos_uso::{DetalleCuenta, ListarCuentas};
use aplicacion::fakes::AlmacenEventosMemoria;
use aplicacion::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, LoteDeCambios, PendienteDeAplicar,
};
use dominio::cambio::MonedaCreada;
use dominio::libro::{
    CategoriaCreada, CuentaCreada, GastoDeGrupoAplicado, MonedaBaseCambiada, MovimientoCorregido,
    MovimientoRegistrado, TasaEliminada, TasaRegistrada, TipoCuenta, TipoMovimiento,
};
use rust_decimal::Decimal;
use tempfile::tempdir;

use crate::sqlite_eventos::{AlmacenEventosSqlite, ruta_base_datos};

fn evento_cuenta(id: &str, cuenta_id: &str) -> EventoLibro {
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

fn evento_categoria(id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:01:00Z".to_string(),
        dispositivo_origen: "dispositivo-1".to_string(),
        datos: DatosEvento::CategoriaCreada(CategoriaCreada {
            categoria_id: "cat-alimentacion".to_string(),
            nombre: "Alimentación".to_string(),
            tipo: TipoMovimiento::Gasto,
            padre_id: None,
        }),
    }
}

fn evento_movimiento(id: &str, cuenta_id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:02:00Z".to_string(),
        dispositivo_origen: format!("dispositivo-{cuenta_id}"),
        datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
            movimiento_id: "movimiento-1".to_string(),
            cuenta_id: cuenta_id.to_string(),
            tipo: TipoMovimiento::Gasto,
            monto: "500.01".to_string(),
            fecha: "2026-10-20".to_string(),
            categoria_id: "cat-alimentacion".to_string(),
            nota: Some("Gasto erróneo".to_string()),
        }),
    }
}

fn evento_ajuste(id: &str, cuenta_id: &str, original_id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:03:00Z".to_string(),
        dispositivo_origen: format!("dispositivo-{cuenta_id}"),
        datos: DatosEvento::MovimientoCorregido(MovimientoCorregido {
            ajuste_id: "ajuste-1".to_string(),
            cuenta_id: cuenta_id.to_string(),
            movimiento_id: original_id.to_string(),
            monto_correcto: "50.01".to_string(),
            diferencia: "450.00".to_string(),
            fecha: "2026-10-20".to_string(),
        }),
    }
}

fn evento_tasa_registrada(id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:04:00Z".to_string(),
        dispositivo_origen: "dispositivo-1".to_string(),
        datos: DatosEvento::TasaRegistrada(TasaRegistrada {
            tasa_id: "tasa-usd-ves".to_string(),
            origen: "USD".to_string(),
            destino: "VES".to_string(),
            valor: "36.50".to_string(),
            fecha: "2026-10-20".to_string(),
            fuente: "BCV".to_string(),
        }),
    }
}

fn evento_tasa_eliminada(id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:05:00Z".to_string(),
        dispositivo_origen: "dispositivo-1".to_string(),
        datos: DatosEvento::TasaEliminada(TasaEliminada {
            tasa_id: "tasa-usd-ves".to_string(),
        }),
    }
}

fn evento_moneda_base_cambiada(id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:06:00Z".to_string(),
        dispositivo_origen: "dispositivo-1".to_string(),
        datos: DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
            codigo: "EUR".to_string(),
        }),
    }
}

fn evento_moneda_creada(id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-10-20T12:07:00Z".to_string(),
        dispositivo_origen: "dispositivo-1".to_string(),
        datos: DatosEvento::MonedaCreada(MonedaCreada {
            codigo: "CLP".to_string(),
            nombre: "Peso chileno".to_string(),
            simbolo: "$".to_string(),
            decimales: 0,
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
    let ev_cuenta = evento_cuenta("evento-1", "cuenta-1");
    let ev_cat = evento_categoria("evento-2");
    let ev_mov = evento_movimiento("evento-3", "cuenta-1");
    let ev_ajuste = evento_ajuste("evento-4", "cuenta-1", "movimiento-1");
    let ev_tasa = evento_tasa_registrada("evento-5");
    let ev_tasa_eliminada = evento_tasa_eliminada("evento-6");
    let ev_moneda_base = evento_moneda_base_cambiada("evento-7");
    let ev_moneda = evento_moneda_creada("evento-8");

    let esperados = vec![
        ev_cuenta,
        ev_cat.clone(),
        ev_mov.clone(),
        ev_ajuste.clone(),
        ev_tasa,
        ev_tasa_eliminada,
        ev_moneda_base,
        ev_moneda,
    ];

    for evento in esperados.iter().cloned() {
        AlmacenEventos::guardar(&mut almacen, evento)
            .expect("guardar el evento de contrato debe funcionar");
    }

    let recuperados = AlmacenEventos::listar(&almacen).expect("listar eventos debe funcionar");
    assert_eq!(recuperados, esperados);

    let DatosEvento::MovimientoRegistrado(movimiento) = &recuperados[2].datos else {
        panic!("se esperaba recuperar un movimiento registrado");
    };
    assert_eq!(
        movimiento,
        match &ev_mov.datos {
            DatosEvento::MovimientoRegistrado(movimiento) => movimiento,
            _ => unreachable!(),
        }
    );
    assert_eq!(
        Decimal::from_str_exact(&movimiento.monto).expect("monto decimal válido"),
        Decimal::new(50_001, 2)
    );

    let DatosEvento::MovimientoCorregido(ajuste) = &recuperados[3].datos else {
        panic!("se esperaba recuperar un ajuste");
    };
    assert_eq!(ajuste.movimiento_id, movimiento.movimiento_id);
    assert_eq!(
        Decimal::from_str_exact(&ajuste.diferencia).expect("diferencia decimal válida"),
        Decimal::new(45_000, 2)
    );

    let DatosEvento::CategoriaCreada(categoria) = &recuperados[1].datos else {
        panic!("se esperaba recuperar la categoría");
    };
    assert_eq!(categoria.categoria_id, "cat-alimentacion");
    assert_eq!(categoria.tipo, TipoMovimiento::Gasto);

    // Prueba de idempotencia (INV-13): guardar un evento duplicado no altera el estado
    let mut almacen = crear_almacen();
    let guardado = evento_categoria("cat-alimentacion");
    AlmacenEventos::guardar(&mut almacen, guardado.clone())
        .expect("guardar el evento por primera vez debe funcionar");
    AlmacenEventos::guardar(&mut almacen, guardado.clone())
        .expect("guardar el mismo evento nuevamente debe funcionar");
    assert_eq!(
        AlmacenEventos::listar(&almacen).expect("listar eventos debe funcionar"),
        vec![guardado]
    );

    // Una corrección se agrega al historial y no reemplaza ni modifica al original (INV-04).
    let mut almacen = crear_almacen();
    AlmacenEventos::guardar(&mut almacen, ev_mov.clone())
        .expect("guardar el movimiento original debe funcionar");
    AlmacenEventos::guardar(&mut almacen, ev_ajuste.clone())
        .expect("guardar el ajuste debe funcionar");
    let historial =
        AlmacenEventos::listar(&almacen).expect("listar el historial corregido debe funcionar");
    assert_eq!(historial, vec![ev_mov.clone(), ev_ajuste]);
    assert_eq!(historial[0], ev_mov);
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

fn evento_gasto_de_grupo(id: &str, origen_id: &str) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: "2026-11-16T12:00:00Z".to_string(),
        dispositivo_origen: "dispositivo-1".to_string(),
        datos: DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
            origen_id: origen_id.to_string(),
            cuenta_id: "cuenta-1".to_string(),
            grupo_id: "g-1".to_string(),
            categoria_id: "cat-otros-gastos".to_string(),
            grupo_nombre: "Viaje".to_string(),
            gasto_id: "gasto-1".to_string(),
            concepto: "Cena".to_string(),
            monto: "10.00".to_string(),
            fecha: "2026-11-16".to_string(),
            con_residuo: false,
        }),
    }
}

/// Entrega 7 — mismas pruebas de contrato que [`verificar_contrato`], pero
/// para las operaciones de sincronización: deben comportarse igual en
/// memoria y en SQLite.
fn verificar_contrato_sincronizacion<T>(mut crear_almacen: impl FnMut() -> T)
where
    T: AlmacenEventos,
    T::Error: Debug,
{
    let almacen = crear_almacen();
    assert_eq!(
        almacen
            .cursor_sincronizacion()
            .expect("el cursor debe poder leerse"),
        0,
        "el cursor es 0 si nunca se sincronizó"
    );

    let mut almacen = crear_almacen();
    let lote = LoteDeCambios {
        eventos_nuevos: vec![evento_gasto_de_grupo("ev-1", "origen-1")],
        pendientes_nuevos: vec![PendienteDeAplicar {
            origen_id: "origen-2".to_string(),
            grupo_id: "g-2".to_string(),
            datos: r#"{"monto":"5.00"}"#.to_string(),
            llegada: "2026-11-16T12:00:00Z".to_string(),
        }],
        ids_pendientes_resueltos: vec![],
        cuentas_por_grupo_actualizadas: vec![],
        nuevo_cursor: 7,
        sincronizado_en: Some("2026-11-16T12:00:00Z".to_string()),
    };

    almacen
        .aplicar_lote_de_cambios(lote.clone())
        .expect("aplicar el lote debe funcionar");

    assert_eq!(
        almacen.listar().expect("listar debe funcionar"),
        vec![evento_gasto_de_grupo("ev-1", "origen-1")]
    );
    assert_eq!(
        almacen
            .listar_pendientes()
            .expect("listar pendientes debe funcionar")
            .len(),
        1
    );
    assert_eq!(
        almacen
            .cursor_sincronizacion()
            .expect("el cursor debe poder leerse"),
        7
    );

    // Reaplicar el mismo lote dos veces deja el mismo estado (INV-13):
    // nada se duplica.
    almacen
        .aplicar_lote_de_cambios(lote)
        .expect("reaplicar el lote no debe fallar");
    assert_eq!(almacen.listar().expect("listar debe funcionar").len(), 1);
    assert_eq!(
        almacen
            .listar_pendientes()
            .expect("listar pendientes debe funcionar")
            .len(),
        1
    );

    // Resolver el pendiente (se eligió cuenta) lo saca de la lista.
    almacen
        .aplicar_lote_de_cambios(LoteDeCambios {
            eventos_nuevos: vec![evento_gasto_de_grupo("ev-2", "origen-2")],
            pendientes_nuevos: vec![],
            ids_pendientes_resueltos: vec!["origen-2".to_string()],
            cuentas_por_grupo_actualizadas: vec![],
            nuevo_cursor: 7,
            sincronizado_en: Some("2026-11-16T12:05:00Z".to_string()),
        })
        .expect("resolver el pendiente no debe fallar");
    assert!(
        almacen
            .listar_pendientes()
            .expect("listar pendientes debe funcionar")
            .is_empty()
    );
    assert_eq!(almacen.listar().expect("listar debe funcionar").len(), 2);
}

#[test]
fn almacen_eventos_memoria_cumple_el_contrato_de_sincronizacion() {
    verificar_contrato_sincronizacion(AlmacenEventosMemoria::nuevo);
}

#[test]
fn almacen_eventos_sqlite_cumple_el_contrato_de_sincronizacion() {
    verificar_contrato_sincronizacion(|| {
        AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir SQLite en memoria")
    });
}

/// Entrega 8 — `listar` debe devolver el orden determinista (momento,
/// dispositivo, id), no el orden en que cada implementación recibió los
/// eventos. Se guardan deliberadamente en el orden contrario al esperado.
fn verificar_contrato_orden_determinista<T>(mut crear_almacen: impl FnMut() -> T)
where
    T: AlmacenEventos,
    T::Error: Debug,
{
    let mut almacen = crear_almacen();

    // Se guarda primero el más tardío, luego el más temprano: si el orden
    // fuera el de inserción, "tarde" quedaría antes que "temprano".
    let tarde = evento_gasto_de_grupo_con(
        "evento-b",
        "origen-b",
        "2026-11-20T09:00:00Z",
        "dispositivo-z",
    );
    let temprano = evento_gasto_de_grupo_con(
        "evento-a",
        "origen-a",
        "2026-11-20T08:00:00Z",
        "dispositivo-a",
    );
    // Mismo momento que `temprano`, pero otro dispositivo: debe desempatar
    // por dispositivo.
    let mismo_momento_otro_dispositivo = evento_gasto_de_grupo_con(
        "evento-c",
        "origen-c",
        "2026-11-20T08:00:00Z",
        "dispositivo-b",
    );

    AlmacenEventos::guardar(&mut almacen, tarde.clone()).expect("no se pudo guardar 'tarde'");
    AlmacenEventos::guardar(&mut almacen, temprano.clone()).expect("no se pudo guardar 'temprano'");
    AlmacenEventos::guardar(&mut almacen, mismo_momento_otro_dispositivo.clone())
        .expect("no se pudo guardar el tercero");

    let ids: Vec<String> = AlmacenEventos::listar(&almacen)
        .expect("listar debe funcionar")
        .into_iter()
        .map(|evento| evento.id)
        .collect();

    assert_eq!(
        ids,
        vec![temprano.id, mismo_momento_otro_dispositivo.id, tarde.id]
    );
}

#[test]
fn almacen_eventos_memoria_respeta_el_orden_determinista() {
    verificar_contrato_orden_determinista(AlmacenEventosMemoria::nuevo);
}

#[test]
fn almacen_eventos_sqlite_respeta_el_orden_determinista() {
    verificar_contrato_orden_determinista(|| {
        AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir SQLite en memoria")
    });
}

fn evento_gasto_de_grupo_con(
    id: &str,
    origen_id: &str,
    momento: &str,
    dispositivo: &str,
) -> EventoLibro {
    EventoLibro {
        id: id.to_string(),
        momento: momento.to_string(),
        dispositivo_origen: dispositivo.to_string(),
        datos: DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
            origen_id: origen_id.to_string(),
            cuenta_id: "cuenta-1".to_string(),
            grupo_id: "g-1".to_string(),
            categoria_id: "cat-otros-gastos".to_string(),
            grupo_nombre: "Viaje".to_string(),
            gasto_id: "gasto-1".to_string(),
            concepto: "Cena".to_string(),
            monto: "10.00".to_string(),
            fecha: "2026-11-20".to_string(),
            con_residuo: false,
        }),
    }
}

/// Entrega 8 — `importar_eventos` debe comportarse igual en memoria y en
/// SQLite: lo nuevo se guarda, lo idéntico ya guardado se reconoce sin
/// duplicar, y lo que choca de id con otro contenido se rechaza sin tocar
/// lo que ya había ni afectar al resto del lote.
fn verificar_contrato_importacion<T>(mut crear_almacen: impl FnMut() -> T)
where
    T: AlmacenEventos,
    T::Error: Debug,
{
    let mut almacen = crear_almacen();
    let original = evento_gasto_de_grupo("ev-1", "origen-1");
    AlmacenEventos::guardar(&mut almacen, original.clone())
        .expect("no se pudo guardar el evento original");

    let nuevo = evento_gasto_de_grupo("ev-2", "origen-2");
    let informe = almacen
        .importar_eventos(vec![original.clone(), nuevo.clone()])
        .expect("importar debe funcionar");

    assert_eq!(informe.nuevos, 1);
    assert_eq!(informe.existentes, 1);
    assert!(informe.rechazados.is_empty());
    let eventos = AlmacenEventos::listar(&almacen).expect("listar debe funcionar");
    assert_eq!(eventos.len(), 2);

    // El mismo id "ev-1" con otro contenido (otro monto): se rechaza, y el
    // evento original guardado no cambia.
    let mut en_conflicto = evento_gasto_de_grupo("ev-1", "origen-1");
    en_conflicto.datos = DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
        monto: "99.99".to_string(),
        ..match en_conflicto.datos {
            DatosEvento::GastoDeGrupoAplicado(datos) => datos,
            _ => unreachable!(),
        }
    });

    let informe = almacen
        .importar_eventos(vec![en_conflicto])
        .expect("importar debe funcionar aunque rechace algo");

    assert_eq!(informe.nuevos, 0);
    assert_eq!(informe.existentes, 0);
    assert_eq!(informe.rechazados.len(), 1);
    assert_eq!(informe.rechazados[0].id, "ev-1");

    let eventos = AlmacenEventos::listar(&almacen).expect("listar debe funcionar");
    assert_eq!(eventos.len(), 2, "no se duplicó ni se perdió nada");
    assert!(
        eventos.contains(&original),
        "el evento original no debe haber cambiado"
    );
}

#[test]
fn almacen_eventos_memoria_cumple_el_contrato_de_importacion() {
    verificar_contrato_importacion(AlmacenEventosMemoria::nuevo);
}

#[test]
fn almacen_eventos_sqlite_cumple_el_contrato_de_importacion() {
    verificar_contrato_importacion(|| {
        AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir SQLite en memoria")
    });
}

#[test]
fn almacen_eventos_sqlite_persiste_eventos_tras_cerrar_y_reabrir() {
    let directorio = tempdir().expect("no se pudo crear directorio temporal");
    let ruta = ruta_base_datos(directorio.path()).expect("no se pudo preparar la ruta");
    let esperados = vec![
        evento_cuenta("evento-1", "cuenta-1"),
        evento_categoria("evento-2"),
        evento_movimiento("evento-3", "cuenta-1"),
        evento_ajuste("evento-4", "cuenta-1", "movimiento-1"),
        evento_tasa_registrada("evento-5"),
        evento_tasa_eliminada("evento-6"),
        evento_moneda_base_cambiada("evento-7"),
        evento_moneda_creada("evento-8"),
    ];

    // Lo que el usuario ve antes de cerrar: el detalle (saldo, composición,
    // movimientos y marcas) y el listado de "Mis cuentas".
    let (detalle_antes, listado_antes) = {
        let mut almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir SQLite");
        for evento in esperados.iter().cloned() {
            AlmacenEventos::guardar(&mut almacen, evento).expect("no se pudo guardar el evento");
        }
        (
            DetalleCuenta::nuevo(&almacen)
                .ejecutar("cuenta-1")
                .expect("no se pudo calcular el detalle"),
            ListarCuentas::nuevo(&almacen)
                .ejecutar()
                .expect("no se pudieron listar las cuentas"),
        )
    };

    let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo reabrir SQLite");
    let recuperados =
        AlmacenEventos::listar(&almacen).expect("no se pudieron recuperar los eventos");

    assert_eq!(recuperados, esperados);

    // Movimientos, marca de corregido y saldos idénticos tras reabrir.
    let detalle = DetalleCuenta::nuevo(&almacen)
        .ejecutar("cuenta-1")
        .expect("no se pudo calcular el detalle tras reabrir");
    assert_eq!(detalle, detalle_antes);
    assert_eq!(
        ListarCuentas::nuevo(&almacen)
            .ejecutar()
            .expect("no se pudieron listar las cuentas tras reabrir"),
        listado_antes
    );

    // 123.45 − 500.01 + 450.00 (ajuste) = 73.44
    assert_eq!(detalle.saldo_actual, "73.44");
    assert_eq!(listado_antes.cuentas[0].saldo, "73.44");
    let original = detalle
        .movimientos
        .iter()
        .find(|m| m.id == "movimiento-1")
        .expect("el original sigue en el historial");
    assert!(original.corregido);
    let ajuste = detalle
        .movimientos
        .iter()
        .find(|m| m.es_ajuste)
        .expect("el ajuste sigue en el historial");
    assert_eq!(
        ajuste.movimiento_original_id.as_deref(),
        Some("movimiento-1")
    );
}
