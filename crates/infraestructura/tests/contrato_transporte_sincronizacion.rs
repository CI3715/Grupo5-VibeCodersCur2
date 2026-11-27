use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use git2::Repository;
use tempfile::TempDir;

use aplicacion::fakes::{DestinoSincronizacionMemoria, TransporteSincronizacionMemoria};
use aplicacion::puertos::{
    ErrorTransporteSincronizacion, LoteSincronizacion, TransporteSincronizacion,
};
use infraestructura::TransporteCarpeta;
use infraestructura::transporte_git::TransporteGit;

fn lote(id: &str, dispositivo: &str, contenido: &[u8]) -> LoteSincronizacion {
    LoteSincronizacion {
        id: id.to_string(),
        dispositivo_origen: dispositivo.to_string(),
        contenido: contenido.to_vec(),
    }
}

/// Ejecuta el comportamiento que debe cumplir cualquier implementación
/// de TransporteSincronizacion.
///
/// La fábrica recibe el nombre del dispositivo y devuelve un transporte
/// apuntando al mismo destino compartido que los demás dispositivos.
fn ejecutar_contrato<F, T>(mut crear: F)
where
    F: FnMut(&str) -> T,
    T: TransporteSincronizacion,
{
    // A envía -> B recibe.
    {
        let mut laptop = crear("laptop");
        let mut telefono = crear("telefono");

        let enviado = lote("contrato-lote-001", "laptop", b"contenido cifrado 1");

        laptop.enviar(&enviado).expect("laptop debe poder enviar");

        laptop.publicar().expect("laptop debe poder publicar");

        let recibidos = telefono.traer(&[]).expect("telefono debe poder traer");

        assert_eq!(recibidos, vec![enviado]);
    }

    // Un dispositivo nunca trae sus propios lotes.
    {
        let mut laptop = crear("laptop");

        let propios = laptop.traer(&[]).expect("laptop debe poder consultar");

        assert!(
            propios.is_empty(),
            "un dispositivo no debe recibir sus propios lotes"
        );
    }

    // Un lote marcado como leído deja de aparecer.
    {
        let mut telefono = crear("telefono");

        let leidos = vec!["contrato-lote-001".to_string()];

        let recibidos = telefono
            .traer(&leidos)
            .expect("telefono debe poder consultar nuevamente");

        assert!(
            recibidos.is_empty(),
            "un lote leído no debe volver a aparecer"
        );
    }

    // Reenviar exactamente el mismo lote debe ser idempotente.
    {
        let mut laptop = crear("laptop");

        let enviado = lote("contrato-lote-001", "laptop", b"contenido cifrado 1");

        laptop
            .enviar(&enviado)
            .expect("reenviar el mismo lote debe ser seguro");
    }

    // Mismo id con distinto contenido debe rechazarse.
    {
        let mut laptop = crear("laptop");

        let alterado = lote("contrato-lote-001", "laptop", b"contenido ALTERADO");

        let resultado = laptop.enviar(&alterado);

        assert_eq!(resultado, Err(ErrorTransporteSincronizacion::Interno));
    }

    // Un dispositivo no puede escribir lotes en nombre de otro.
    {
        let mut laptop = crear("laptop");

        let falso = lote("contrato-lote-falso", "telefono", b"contenido");

        let resultado = laptop.enviar(&falso);

        assert_eq!(resultado, Err(ErrorTransporteSincronizacion::Interno));
    }
}

#[test]
fn memoria_cumple_contrato_transporte_sincronizacion() {
    let destino = DestinoSincronizacionMemoria::nuevo();

    ejecutar_contrato(|dispositivo| {
        TransporteSincronizacionMemoria::nuevo(dispositivo, destino.clone())
    });
}

#[test]
fn carpeta_cumple_contrato_transporte_sincronizacion() {
    let carpeta = carpeta_temporal("contrato-transporte");

    fs::create_dir_all(&carpeta).expect("se debe poder crear la carpeta temporal");

    ejecutar_contrato(|dispositivo| TransporteCarpeta::nuevo(carpeta.clone(), dispositivo));

    fs::remove_dir_all(&carpeta).expect("se debe poder limpiar la carpeta temporal");
}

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

#[test]
fn git_cumple_contrato_transporte_sincronizacion() {
    let temporal = TempDir::new().expect("se debe poder crear el directorio temporal");

    let remoto = temporal.path().join("remoto.git");

    Repository::init_bare(&remoto).expect("se debe poder crear el repositorio Git remoto");

    let copias = temporal.path().join("copias");
    let url = remoto.to_string_lossy().into_owned();

    ejecutar_contrato(|dispositivo| {
        TransporteGit::nuevo(url.clone(), copias.join(dispositivo), dispositivo, None)
            .expect("se debe poder crear el transporte Git")
    });
}
