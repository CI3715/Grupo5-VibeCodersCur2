use aplicacion::casos_uso::{
    CambiarMonedaBase, ConsultarPatrimonio, RegistrarTasa, SolicitudRegistrarTasa,
};
use aplicacion::fakes::{
    AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
};
use aplicacion::puertos::{AlmacenEventos, DatosEvento, EventoLibro};
use dominio::libro::{CuentaCreada, TipoCuenta};

fn cuenta(
    evento_id: &str,
    cuenta_id: &str,
    nombre: &str,
    moneda: &str,
    saldo: &str,
) -> EventoLibro {
    EventoLibro {
        id: evento_id.to_string(),
        momento: "2026-10-15T10:00:00Z".to_string(),
        dispositivo_origen: "dispositivo-prueba".to_string(),
        datos: DatosEvento::CuentaCreada(CuentaCreada {
            cuenta_id: cuenta_id.to_string(),
            nombre: nombre.to_string(),
            tipo: TipoCuenta::Banco,
            moneda: moneda.to_string(),
            saldo_inicial: saldo.to_string(),
        }),
    }
}

fn cambiar_moneda_base(
    almacen: &mut AlmacenEventosMemoria,
    reloj: &RelojFalso,
    codigo: &str,
    evento_id: &str,
) {
    let ids = GeneradorIdsFalso::nuevo(vec![evento_id.to_string()]);
    let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-prueba");
    CambiarMonedaBase::nuevo(almacen, reloj, &ids, &dispositivo)
        .ejecutar(codigo)
        .expect("se debe poder cambiar la moneda base");
}

// Ayudante de prueba: cada argumento es un campo de la tasa.
#[allow(clippy::too_many_arguments)]
fn registrar_tasa(
    almacen: &mut AlmacenEventosMemoria,
    reloj: &RelojFalso,
    tasa_id: &str,
    evento_id: &str,
    origen: &str,
    destino: &str,
    valor: &str,
    fecha: &str,
    fuente: &str,
) {
    let ids = GeneradorIdsFalso::nuevo(vec![tasa_id.to_string(), evento_id.to_string()]);
    let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-prueba");
    RegistrarTasa::nuevo(almacen, reloj, &ids, &dispositivo)
        .ejecutar(SolicitudRegistrarTasa {
            origen: origen.to_string(),
            destino: destino.to_string(),
            valor: valor.to_string(),
            fecha: fecha.to_string(),
            fuente: fuente.to_string(),
        })
        .expect("se debe poder registrar la tasa");
}

#[test]
fn reproduce_el_ejemplo_23_de_patrimonio_consolidado() {
    let mut almacen = AlmacenEventosMemoria::nuevo();
    let reloj = RelojFalso::nuevo("2026-10-23T12:00:00Z");

    for evento in [
        cuenta(
            "cuenta-evento-ves",
            "cuenta-ves",
            "Efectivo bolívares",
            "VES",
            "88700.00",
        ),
        cuenta(
            "cuenta-evento-usd",
            "cuenta-usd",
            "Banco en dólares",
            "USD",
            "200.00",
        ),
        cuenta(
            "cuenta-evento-usdt",
            "cuenta-usdt",
            "Billetera USDT",
            "USDT",
            "50.00",
        ),
    ] {
        almacen
            .guardar(evento)
            .expect("se debe poder guardar el evento de cuenta");
    }

    cambiar_moneda_base(&mut almacen, &reloj, "VES", "evento-base-ves");
    registrar_tasa(
        &mut almacen,
        &reloj,
        "tasa-usd-ves",
        "evento-tasa-usd-ves",
        "USD",
        "VES",
        "887.00",
        "2026-10-20",
        "BCV",
    );
    registrar_tasa(
        &mut almacen,
        &reloj,
        "tasa-usdt-ves",
        "evento-tasa-usdt-ves",
        "USDT",
        "VES",
        "1000.00",
        "2026-10-21",
        "casa de cambio",
    );

    let patrimonio_ves = ConsultarPatrimonio::nuevo(&almacen, &reloj)
        .ejecutar("2026-10-23")
        .expect("se debe poder consultar el patrimonio en VES");

    assert_eq!(patrimonio_ves.moneda_base, "VES");

    let mut subtotales_ves = patrimonio_ves
        .subtotales
        .iter()
        .map(|subtotal| (subtotal.moneda.as_str(), subtotal.total.as_str()))
        .collect::<Vec<_>>();

    subtotales_ves.sort_unstable();

    assert_eq!(
        subtotales_ves,
        vec![("USD", "200.00"), ("USDT", "50.00"), ("VES", "88700.00"),]
    );

    let consolidado_ves = &patrimonio_ves.consolidado;
    assert!(
        patrimonio_ves.faltantes.is_empty(),
        "todas las monedas tienen tasa hacia VES"
    );
    assert_eq!(consolidado_ves.total, "316100.00");
    assert_eq!(consolidado_ves.tasas_usadas.len(), 2);

    let tasa_usd_ves = consolidado_ves
        .tasas_usadas
        .iter()
        .find(|tasa| tasa.origen == "USD" && tasa.destino == "VES")
        .expect("debe usar la tasa USD -> VES");

    assert_eq!(tasa_usd_ves.valor, "887.00");
    assert_eq!(tasa_usd_ves.fecha, "2026-10-20");
    assert_eq!(tasa_usd_ves.fuente, "BCV");
    assert!(!tasa_usd_ves.inversa);

    let tasa_usdt_ves = consolidado_ves
        .tasas_usadas
        .iter()
        .find(|tasa| tasa.origen == "USDT" && tasa.destino == "VES")
        .expect("debe usar la tasa USDT -> VES");

    assert_eq!(tasa_usdt_ves.valor, "1000.00");
    assert_eq!(tasa_usdt_ves.fecha, "2026-10-21");
    assert_eq!(tasa_usdt_ves.fuente, "casa de cambio");
    assert!(!tasa_usdt_ves.inversa);
    let reloj_cambio_usd = RelojFalso::nuevo("2026-10-23T12:00:01Z");

    cambiar_moneda_base(&mut almacen, &reloj_cambio_usd, "USD", "evento-base-usd");

    let patrimonio_usd_sin_tasa = ConsultarPatrimonio::nuevo(&almacen, &reloj)
        .ejecutar("2026-10-23")
        .expect("se debe poder consultar el patrimonio en USD");

    assert_eq!(patrimonio_usd_sin_tasa.moneda_base, "USD");
    assert_eq!(patrimonio_usd_sin_tasa.cuentas, patrimonio_ves.cuentas);
    assert_eq!(
        patrimonio_usd_sin_tasa.subtotales,
        patrimonio_ves.subtotales
    );
    // Total parcial (pedido por el profesor): 88.700 / 887 = 100 USD más los
    // 200 USD; los 50 USDT quedan fuera hasta que haya tasa, y se avisa.
    assert_eq!(patrimonio_usd_sin_tasa.consolidado.total, "300.00");
    assert_eq!(patrimonio_usd_sin_tasa.consolidado.tasas_usadas.len(), 1);
    assert!(patrimonio_usd_sin_tasa.consolidado.tasas_usadas[0].inversa);
    assert_eq!(
        patrimonio_usd_sin_tasa.faltantes.len(),
        1,
        "debe avisar que falta la tasa USDT -> USD"
    );
    assert_eq!(patrimonio_usd_sin_tasa.faltantes[0].origen, "USDT");
    assert_eq!(patrimonio_usd_sin_tasa.faltantes[0].destino, "USD");
    assert_eq!(
        patrimonio_usd_sin_tasa.faltantes[0].hasta_fecha,
        "2026-10-23"
    );

    registrar_tasa(
        &mut almacen,
        &reloj,
        "tasa-usdt-usd",
        "evento-tasa-usdt-usd",
        "USDT",
        "USD",
        "1.00",
        "2026-10-22",
        "casa de cambio",
    );

    let patrimonio_usd_completo = ConsultarPatrimonio::nuevo(&almacen, &reloj)
        .ejecutar("2026-10-23")
        .expect("se debe poder consultar el patrimonio con todas las tasas");

    let consolidado_usd = &patrimonio_usd_completo.consolidado;
    assert_eq!(consolidado_usd.total, "350.00");
    assert!(patrimonio_usd_completo.faltantes.is_empty());
    assert_eq!(consolidado_usd.tasas_usadas.len(), 2);

    let tasa_usd_ves_inversa = consolidado_usd
        .tasas_usadas
        .iter()
        .find(|tasa| tasa.origen == "USD" && tasa.destino == "VES")
        .expect("debe usar la inversa de USD -> VES");

    assert_eq!(tasa_usd_ves_inversa.valor, "887.00");
    assert!(tasa_usd_ves_inversa.inversa);

    let tasa_usdt_usd = consolidado_usd
        .tasas_usadas
        .iter()
        .find(|tasa| tasa.origen == "USDT" && tasa.destino == "USD")
        .expect("debe usar la tasa USDT -> USD");

    assert_eq!(tasa_usdt_usd.valor, "1.00");
    assert!(!tasa_usdt_usd.inversa);
}
