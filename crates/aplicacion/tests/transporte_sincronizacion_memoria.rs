use aplicacion::fakes::{DestinoSincronizacionMemoria, TransporteSincronizacionMemoria};
use aplicacion::puertos::{
    ErrorTransporteSincronizacion, LoteSincronizacion, TransporteSincronizacion,
};

fn lote(id: &str, dispositivo: &str, contenido: &[u8]) -> LoteSincronizacion {
    LoteSincronizacion {
        id: id.to_string(),
        dispositivo_origen: dispositivo.to_string(),
        contenido: contenido.to_vec(),
    }
}

#[test]
fn un_dispositivo_recibe_lotes_de_otro_dispositivo() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    let mut telefono = TransporteSincronizacionMemoria::nuevo("telefono", destino);

    let lote_laptop = lote("lote-laptop-001", "laptop", b"contenido cifrado");

    laptop
        .enviar(&lote_laptop)
        .expect("laptop debe poder enviar el lote");

    laptop.publicar().expect("memoria debe poder publicar");

    let recibidos = telefono
        .traer(&[])
        .expect("telefono debe poder traer lotes");

    assert_eq!(recibidos, vec![lote_laptop]);
}

#[test]
fn un_dispositivo_no_recibe_sus_propios_lotes() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino);

    let lote_laptop = lote("lote-laptop-001", "laptop", b"contenido cifrado");

    laptop
        .enviar(&lote_laptop)
        .expect("laptop debe poder enviar el lote");

    let recibidos = laptop
        .traer(&[])
        .expect("laptop debe poder consultar el destino");

    assert!(
        recibidos.is_empty(),
        "un dispositivo nunca debe traerse sus propios lotes"
    );
}

#[test]
fn un_lote_ya_leido_no_vuelve_a_aparecer() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    let mut telefono = TransporteSincronizacionMemoria::nuevo("telefono", destino);

    let lote_laptop = lote("lote-laptop-001", "laptop", b"contenido cifrado");

    laptop
        .enviar(&lote_laptop)
        .expect("laptop debe poder enviar");

    let primera_lectura = telefono
        .traer(&[])
        .expect("telefono debe poder traer lotes");

    assert_eq!(primera_lectura.len(), 1);

    let ya_leidos = vec!["lote-laptop-001".to_string()];

    let segunda_lectura = telefono
        .traer(&ya_leidos)
        .expect("telefono debe poder volver a consultar");

    assert!(
        segunda_lectura.is_empty(),
        "un lote marcado como leído no debe volver a aparecer"
    );
}

#[test]
fn reenviar_el_mismo_lote_es_idempotente() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    let lote_laptop = lote("lote-laptop-001", "laptop", b"contenido cifrado");

    laptop
        .enviar(&lote_laptop)
        .expect("primer envío debe funcionar");

    laptop
        .enviar(&lote_laptop)
        .expect("repetir el mismo envío debe ser seguro");

    assert_eq!(
        destino.cantidad_lotes(),
        1,
        "el mismo lote no debe duplicarse"
    );
}

#[test]
fn mismo_id_con_contenido_distinto_se_rechaza() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    let original = lote("lote-laptop-001", "laptop", b"contenido original");

    let alterado = lote("lote-laptop-001", "laptop", b"contenido diferente");

    laptop
        .enviar(&original)
        .expect("el lote original debe poder enviarse");

    let resultado = laptop.enviar(&alterado);

    assert_eq!(resultado, Err(ErrorTransporteSincronizacion::Interno));

    assert_eq!(
        destino.cantidad_lotes(),
        1,
        "el lote original debe permanecer intacto"
    );
}

#[test]
fn un_dispositivo_no_puede_escribir_lotes_de_otro() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    let lote_telefono = lote("lote-telefono-001", "telefono", b"contenido");

    let resultado = laptop.enviar(&lote_telefono);

    assert_eq!(resultado, Err(ErrorTransporteSincronizacion::Interno));

    assert_eq!(destino.cantidad_lotes(), 0);
}

#[test]
fn traer_devuelve_un_orden_estable() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    let mut telefono = TransporteSincronizacionMemoria::nuevo("telefono", destino.clone());

    let mut tablet = TransporteSincronizacionMemoria::nuevo("tablet", destino);

    telefono
        .enviar(&lote("lote-003", "telefono", b"tercero"))
        .unwrap();

    tablet
        .enviar(&lote("lote-001", "tablet", b"primero"))
        .unwrap();

    telefono
        .enviar(&lote("lote-002", "telefono", b"segundo"))
        .unwrap();

    let recibidos = laptop.traer(&[]).unwrap();

    let ids = recibidos
        .iter()
        .map(|lote| lote.id.as_str())
        .collect::<Vec<_>>();

    assert_eq!(ids, vec!["lote-001", "lote-002", "lote-003",]);
}

#[test]
fn destino_inaccesible_impide_traer_enviar_y_publicar() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    let mut laptop = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

    destino.establecer_accesible(false);

    let resultado_traer = laptop.traer(&[]);

    assert_eq!(
        resultado_traer,
        Err(ErrorTransporteSincronizacion::DestinoInaccesible)
    );

    let resultado_enviar = laptop.enviar(&lote("lote-laptop-001", "laptop", b"contenido"));

    assert_eq!(
        resultado_enviar,
        Err(ErrorTransporteSincronizacion::DestinoInaccesible)
    );

    let resultado_publicar = laptop.publicar();

    assert_eq!(
        resultado_publicar,
        Err(ErrorTransporteSincronizacion::DestinoInaccesible)
    );

    assert_eq!(
        destino.cantidad_lotes(),
        0,
        "un fallo de acceso no debe escribir datos parcialmente"
    );
}
