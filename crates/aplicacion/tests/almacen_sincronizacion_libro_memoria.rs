use aplicacion::fakes::AlmacenSincronizacionLibroMemoria;
use aplicacion::puertos::{AlmacenSincronizacionLibro, DestinoLibro, TipoDestinoLibro};

#[test]
fn recuerda_lotes_ya_leidos() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    assert!(!almacen.lote_ya_leido("lote-001").unwrap());

    almacen
        .marcar_lote_leido("lote-001", "2026-11-26T20:00:00Z")
        .unwrap();

    assert!(almacen.lote_ya_leido("lote-001").unwrap());

    assert_eq!(almacen.cantidad_lotes_leidos(), 1);
}

#[test]
fn marcar_el_mismo_lote_dos_veces_no_lo_duplica() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    almacen
        .marcar_lote_leido("lote-001", "2026-11-26T20:00:00Z")
        .unwrap();

    almacen
        .marcar_lote_leido("lote-001", "2026-11-26T20:01:00Z")
        .unwrap();

    assert_eq!(almacen.cantidad_lotes_leidos(), 1);
}

#[test]
fn recuerda_eventos_ya_enviados() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    almacen
        .marcar_eventos_enviados(
            &["evento-002".to_string(), "evento-001".to_string()],
            "2026-11-26T20:00:00Z",
        )
        .unwrap();

    assert_eq!(
        almacen.eventos_ya_enviados().unwrap(),
        vec!["evento-001".to_string(), "evento-002".to_string(),]
    );
}

#[test]
fn marcar_eventos_repetidos_no_los_duplica() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    almacen
        .marcar_eventos_enviados(&["evento-001".to_string()], "2026-11-26T20:00:00Z")
        .unwrap();

    almacen
        .marcar_eventos_enviados(&["evento-001".to_string()], "2026-11-26T20:01:00Z")
        .unwrap();

    assert_eq!(almacen.cantidad_eventos_enviados(), 1);
}

#[test]
fn guarda_y_reemplaza_el_destino() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    assert_eq!(almacen.destino().unwrap(), None);

    almacen
        .configurar_destino(DestinoLibro {
            tipo: TipoDestinoLibro::Carpeta,
            destino: "C:/sync".to_string(),
        })
        .unwrap();

    assert_eq!(
        almacen.destino().unwrap(),
        Some(DestinoLibro {
            tipo: TipoDestinoLibro::Carpeta,
            destino: "C:/sync".to_string(),
        })
    );

    almacen
        .configurar_destino(DestinoLibro {
            tipo: TipoDestinoLibro::Git,
            destino: "git@example.com:repo.git".to_string(),
        })
        .unwrap();

    assert_eq!(
        almacen.destino().unwrap(),
        Some(DestinoLibro {
            tipo: TipoDestinoLibro::Git,
            destino: "git@example.com:repo.git".to_string(),
        })
    );
}

#[test]
fn recuerda_la_ultima_sincronizacion_exitosa() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    assert_eq!(almacen.ultima_sincronizacion().unwrap(), None);

    almacen.marcar_sincronizado("2026-11-26T20:15:00Z").unwrap();

    assert_eq!(
        almacen.ultima_sincronizacion().unwrap(),
        Some("2026-11-26T20:15:00Z".to_string())
    );
}

#[test]
fn devuelve_los_lotes_ya_leidos() {
    let mut almacen = AlmacenSincronizacionLibroMemoria::nuevo();

    almacen
        .marcar_lote_leido("lote-002", "2026-11-27T00:00:00Z")
        .unwrap();

    almacen
        .marcar_lote_leido("lote-001", "2026-11-27T00:01:00Z")
        .unwrap();

    assert_eq!(
        almacen.lotes_ya_leidos().unwrap(),
        vec!["lote-001".to_string(), "lote-002".to_string(),]
    );
}
