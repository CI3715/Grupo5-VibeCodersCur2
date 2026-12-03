use aplicacion::{
    casos_uso::ListarCuentas,
    fakes::AlmacenEventosMemoria,
    puertos::{AlmacenEventos, DatosEvento, EventoLibro, InformeImportacion},
};
use dominio::libro::{
    CategoriaCreada, CuentaCreada, MovimientoRegistrado, TipoCuenta, TipoMovimiento,
};

fn libro_inicial() -> Vec<EventoLibro> {
    let mut eventos = vec![EventoLibro {
        id: "base-cuenta".into(),
        momento: "2026-11-24T08:00:00Z".into(),
        dispositivo_origen: "beto-laptop".into(),
        datos: DatosEvento::CuentaCreada(CuentaCreada {
            cuenta_id: "efectivo-usd".into(),
            nombre: "Efectivo".into(),
            tipo: TipoCuenta::Efectivo,
            moneda: "USD".into(),
            saldo_inicial: "151.67".into(),
        }),
    }];

    for indice in 0..39 {
        let categoria_id = match indice {
            0 => "cat-gasto".to_string(),
            1 => "cat-ingreso".to_string(),
            _ => format!("cat-{indice}"),
        };
        eventos.push(EventoLibro {
            id: format!("base-categoria-{indice:02}"),
            momento: format!("2026-11-24T08:{:02}:00Z", indice + 1),
            dispositivo_origen: "beto-laptop".into(),
            datos: DatosEvento::CategoriaCreada(CategoriaCreada {
                categoria_id,
                nombre: format!("Categoría {indice}"),
                tipo: if indice == 1 {
                    TipoMovimiento::Ingreso
                } else {
                    TipoMovimiento::Gasto
                },
                padre_id: None,
            }),
        });
    }

    eventos
}

fn movimiento(
    id_evento: &str,
    id_movimiento: &str,
    momento: &str,
    dispositivo: &str,
    tipo: TipoMovimiento,
    monto: &str,
    categoria_id: &str,
) -> EventoLibro {
    EventoLibro {
        id: id_evento.into(),
        momento: momento.into(),
        dispositivo_origen: dispositivo.into(),
        datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
            movimiento_id: id_movimiento.into(),
            cuenta_id: "efectivo-usd".into(),
            tipo,
            monto: monto.into(),
            fecha: "2026-11-24".into(),
            categoria_id: categoria_id.into(),
            nota: None,
        }),
    }
}

fn preparar_dispositivo() -> AlmacenEventosMemoria {
    let mut almacen = AlmacenEventosMemoria::nuevo();
    for evento in libro_inicial() {
        AlmacenEventos::guardar(&mut almacen, evento).unwrap();
    }
    almacen
}

fn saldo(almacen: &AlmacenEventosMemoria) -> String {
    ListarCuentas::nuevo(almacen)
        .ejecutar()
        .unwrap()
        .cuentas
        .into_iter()
        .find(|cuenta| cuenta.id == "efectivo-usd")
        .unwrap()
        .saldo
}

fn aplicar_movimientos_locales(
    laptop: &mut AlmacenEventosMemoria,
    telefono: &mut AlmacenEventosMemoria,
) {
    for evento in [
        movimiento(
            "laptop-almuerzo",
            "mov-laptop-almuerzo",
            "2026-11-24T12:00:00Z",
            "laptop",
            TipoMovimiento::Gasto,
            "20.00",
            "cat-gasto",
        ),
        movimiento(
            "laptop-cafe",
            "mov-laptop-cafe",
            "2026-11-24T16:00:00Z",
            "laptop",
            TipoMovimiento::Gasto,
            "5.00",
            "cat-gasto",
        ),
    ] {
        AlmacenEventos::guardar(laptop, evento).unwrap();
    }
    for evento in [
        movimiento(
            "telefono-ingreso",
            "mov-telefono-ingreso",
            "2026-11-24T12:00:00Z",
            "telefono",
            TipoMovimiento::Ingreso,
            "50.00",
            "cat-ingreso",
        ),
        movimiento(
            "telefono-gasto",
            "mov-telefono-gasto",
            "2026-11-24T18:00:00Z",
            "telefono",
            TipoMovimiento::Gasto,
            "10.00",
            "cat-gasto",
        ),
    ] {
        AlmacenEventos::guardar(telefono, evento).unwrap();
    }
}

fn verificar_convergencia(sincroniza_primero_laptop: bool) {
    let mut laptop = preparar_dispositivo();
    let mut telefono = preparar_dispositivo();
    assert_eq!(laptop.listar().unwrap().len(), 40);
    assert_eq!(saldo(&laptop), "151.67");
    assert_eq!(saldo(&telefono), "151.67");

    aplicar_movimientos_locales(&mut laptop, &mut telefono);
    assert_eq!(laptop.listar().unwrap().len(), 42);
    assert_eq!(telefono.listar().unwrap().len(), 42);
    assert_eq!(saldo(&laptop), "126.67");
    assert_eq!(saldo(&telefono), "191.67");

    let sincronizar = |origen: &AlmacenEventosMemoria,
                       destino: &mut AlmacenEventosMemoria|
     -> InformeImportacion {
        destino.importar_eventos(origen.listar().unwrap()).unwrap()
    };

    if sincroniza_primero_laptop {
        let primero = sincronizar(&laptop, &mut telefono);
        assert_eq!(primero.nuevos, 2);
        let segundo = sincronizar(&telefono, &mut laptop);
        assert_eq!(segundo.nuevos, 2);
    } else {
        let primero = sincronizar(&telefono, &mut laptop);
        assert_eq!(primero.nuevos, 2);
        let segundo = sincronizar(&laptop, &mut telefono);
        assert_eq!(segundo.nuevos, 2);
    }

    assert_eq!(laptop.listar().unwrap().len(), 44);
    assert_eq!(telefono.listar().unwrap().len(), 44);
    assert_eq!(saldo(&laptop), "166.67");
    assert_eq!(saldo(&telefono), "166.67");
    assert_eq!(laptop.listar().unwrap(), telefono.listar().unwrap());

    let repetida = sincronizar(&laptop, &mut telefono);
    assert_eq!(repetida.nuevos, 0);
    assert_eq!(repetida.rechazados.len(), 0);
    let repetida = sincronizar(&telefono, &mut laptop);
    assert_eq!(repetida.nuevos, 0);
    assert_eq!(repetida.rechazados.len(), 0);
    assert_eq!(saldo(&laptop), "166.67");
    assert_eq!(saldo(&telefono), "166.67");
}

#[test]
fn converge_con_laptop_sincronizando_primero() {
    verificar_convergencia(true);
}

#[test]
fn converge_con_telefono_sincronizando_primero() {
    verificar_convergencia(false);
}
