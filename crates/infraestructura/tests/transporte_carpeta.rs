use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use aplicacion::puertos::{
    ErrorTransporteSincronizacion, LoteSincronizacion, TransporteSincronizacion,
};
use infraestructura::TransporteCarpeta;

fn carpeta_temporal(nombre: &str) -> PathBuf {
    let unico = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("el reloj del sistema debe ser válido")
        .as_nanos();

    std::env::temp_dir().join(format!(
        "cuentas-claras-{nombre}-{}-{unico}",
        std::process::id(),
    ))
}

fn lote(id: &str, dispositivo: &str, contenido: &[u8]) -> LoteSincronizacion {
    LoteSincronizacion {
        id: id.to_string(),
        dispositivo_origen: dispositivo.to_string(),
        contenido: contenido.to_vec(),
    }
}

#[test]
fn cada_dispositivo_escribe_unicamente_en_su_carpeta() {
    let raiz = carpeta_temporal("carpeta-propia");

    fs::create_dir_all(&raiz).expect("se debe poder crear la raíz");

    let mut laptop = TransporteCarpeta::nuevo(raiz.clone(), "laptop");

    laptop
        .enviar(&lote("lote-001", "laptop", b"contenido cifrado"))
        .expect("debe poder escribir el lote");

    let archivo = raiz.join("laptop").join("lote-001.lote");

    assert!(
        archivo.exists(),
        "el lote debe quedar dentro de la carpeta del dispositivo"
    );

    assert_eq!(
        fs::read(&archivo).expect("se debe poder leer el lote"),
        b"contenido cifrado"
    );

    assert!(
        !raiz.join("telefono").exists(),
        "enviar desde laptop no debe crear carpetas de otros dispositivos"
    );

    fs::remove_dir_all(&raiz).expect("se debe limpiar la prueba");
}

#[test]
fn un_envio_exitoso_no_deja_archivos_temporales() {
    let raiz = carpeta_temporal("sin-temporales");

    fs::create_dir_all(&raiz).expect("se debe poder crear la raíz");

    let mut laptop = TransporteCarpeta::nuevo(raiz.clone(), "laptop");

    laptop
        .enviar(&lote("lote-001", "laptop", b"contenido"))
        .expect("el envío debe funcionar");

    let carpeta_laptop = raiz.join("laptop");

    let nombres = fs::read_dir(&carpeta_laptop)
        .expect("se debe poder leer la carpeta")
        .map(|entrada| {
            entrada
                .expect("la entrada debe ser válida")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();

    assert_eq!(
        nombres,
        vec!["lote-001.lote".to_string()],
        "después del rename solo debe quedar el lote definitivo"
    );

    assert!(
        nombres.iter().all(|nombre| !nombre.ends_with(".tmp")),
        "no deben quedar temporales después de un envío exitoso"
    );

    fs::remove_dir_all(&raiz).expect("se debe limpiar la prueba");
}

#[test]
fn traer_ignora_archivos_temporales_y_archivos_ajenos_al_formato() {
    let raiz = carpeta_temporal("ignora-temporales");

    let carpeta_telefono = raiz.join("telefono");

    fs::create_dir_all(&carpeta_telefono).expect("se debe poder crear la carpeta remota");

    fs::write(
        carpeta_telefono.join(".lote-001.tmp"),
        b"archivo incompleto",
    )
    .expect("se debe poder crear un temporal");

    fs::write(carpeta_telefono.join("notas.txt"), b"esto no es un lote")
        .expect("se debe poder crear un archivo ajeno");

    let mut laptop = TransporteCarpeta::nuevo(raiz.clone(), "laptop");

    let recibidos = laptop
        .traer(&[])
        .expect("laptop debe poder consultar la carpeta");

    assert!(
        recibidos.is_empty(),
        "solo los archivos .lote definitivos deben ser visibles"
    );

    fs::remove_dir_all(&raiz).expect("se debe limpiar la prueba");
}

#[test]
fn traer_un_lote_no_lo_modifica_ni_lo_elimina() {
    let raiz = carpeta_temporal("lote-inmutable");

    fs::create_dir_all(&raiz).expect("se debe poder crear la raíz");

    let mut telefono = TransporteCarpeta::nuevo(raiz.clone(), "telefono");

    telefono
        .enviar(&lote(
            "lote-telefono-001",
            "telefono",
            b"contenido original",
        ))
        .expect("telefono debe poder enviar");

    let ruta = raiz.join("telefono").join("lote-telefono-001.lote");

    let antes = fs::read(&ruta).expect("el lote debe existir");

    let mut laptop = TransporteCarpeta::nuevo(raiz.clone(), "laptop");

    let recibidos = laptop.traer(&[]).expect("laptop debe poder traer");

    assert_eq!(recibidos.len(), 1);

    let despues = fs::read(&ruta).expect("traer no debe borrar el lote");

    assert_eq!(
        antes, despues,
        "traer no debe modificar el contenido del lote"
    );

    assert!(
        ruta.exists(),
        "los lotes publicados son inmutables y no se eliminan al leerlos"
    );

    fs::remove_dir_all(&raiz).expect("se debe limpiar la prueba");
}

#[test]
fn destino_inexistente_se_reporta_como_inaccesible() {
    let raiz = carpeta_temporal("inexistente");

    assert!(!raiz.exists());

    let mut laptop = TransporteCarpeta::nuevo(raiz, "laptop");

    assert_eq!(
        laptop.traer(&[]),
        Err(ErrorTransporteSincronizacion::DestinoInaccesible)
    );

    assert_eq!(
        laptop.enviar(&lote("lote-001", "laptop", b"contenido",)),
        Err(ErrorTransporteSincronizacion::DestinoInaccesible)
    );

    assert_eq!(
        laptop.publicar(),
        Err(ErrorTransporteSincronizacion::DestinoInaccesible)
    );
}

#[test]
fn identificadores_con_rutas_relativas_se_rechazan() {
    let raiz = carpeta_temporal("ruta-invalida");

    fs::create_dir_all(&raiz).expect("se debe poder crear la raíz");

    let mut laptop = TransporteCarpeta::nuevo(raiz.clone(), "laptop");

    let resultado = laptop.enviar(&lote("../fuera-del-destino", "laptop", b"contenido"));

    assert_eq!(resultado, Err(ErrorTransporteSincronizacion::Interno));

    fs::remove_dir_all(&raiz).expect("se debe limpiar la prueba");
}
