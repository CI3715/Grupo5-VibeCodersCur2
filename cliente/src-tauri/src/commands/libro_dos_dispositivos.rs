//! Pruebas de punta a punta de la Entrega 8 con dos dispositivos: cada uno
//! con su propia base SQLite en disco, sus secretos y su copia del destino,
//! como dos instancias de la app. Usan las mismas funciones que llaman los
//! comandos Tauri, el cifrado real y un repo Git bare local en vez de GitHub.

use std::path::{Path, PathBuf};

use aplicacion::casos_uso::{
    RegistrarMovimiento, SolicitudCrearCuenta, SolicitudRegistrarMovimiento,
};
use tempfile::TempDir;

use super::*;
use crate::adaptadores::SecretosEnMemoria;
use crate::commands::cuentas;
use crate::composicion::Servicios;

const FRASE: &str = "una frase de paso larga";

struct Dispositivo {
    nombre: String,
    directorio: PathBuf,
    servicios: Servicios,
    libro: ServiciosLibro,
}

impl Dispositivo {
    fn nuevo(raiz: &Path, nombre: &str) -> Self {
        let directorio = raiz.join(nombre);
        std::fs::create_dir_all(&directorio).unwrap();
        std::fs::write(directorio.join("device_id.txt"), nombre).unwrap();
        Self {
            nombre: nombre.to_string(),
            servicios: Servicios::abrir(&directorio).unwrap(),
            libro: ServiciosLibro {
                directorio_datos: directorio.clone(),
                secretos: Box::new(SecretosEnMemoria::default()),
                parametros_kdf: ParametrosKdf::nuevos(8, 1, 1).unwrap(),
            },
            directorio,
        }
    }

    /// Cierra y vuelve a abrir la base, como al reiniciar la app. Los
    /// secretos se conservan (en la app viven en el keyring).
    fn reabrir(self) -> Self {
        let Dispositivo {
            nombre,
            directorio,
            servicios,
            libro,
        } = self;
        drop(servicios);
        Self {
            nombre,
            servicios: Servicios::abrir(&directorio).unwrap(),
            libro,
            directorio,
        }
    }

    fn configurar(&self, tipo: &str, destino: &str, frase: &str) -> Result<(), ErrorLibroDto> {
        configurar(
            &self.servicios.almacen,
            self.libro.secretos.as_ref(),
            tipo,
            destino,
            None,
            frase,
        )
    }

    fn sincronizar(&self) -> Result<SincronizarLibroDto, ErrorLibroDto> {
        sincronizar(
            &self.servicios.almacen,
            &self.libro,
            &self.nombre,
            &self.servicios.reloj,
            &self.servicios.generador_ids,
        )
    }

    fn crear_cuenta(&self, nombre: &str, moneda: &str, saldo: &str) -> String {
        cuentas::crear(
            &self.servicios,
            SolicitudCrearCuenta {
                nombre: nombre.into(),
                tipo: "efectivo".into(),
                moneda: moneda.into(),
                saldo_inicial: saldo.into(),
            },
        )
        .unwrap()
        .id
    }

    fn gasto(&self, cuenta_id: &str, monto: &str) {
        let mut almacen = self.servicios.almacen.lock().unwrap();
        RegistrarMovimiento::nuevo(
            &mut *almacen,
            &self.servicios.reloj,
            &self.servicios.generador_ids,
            &self.servicios.dispositivo,
        )
        .ejecutar(SolicitudRegistrarMovimiento {
            cuenta_id: cuenta_id.into(),
            tipo: "gasto".into(),
            monto: monto.into(),
            fecha: "2026-11-20".into(),
            categoria_id: "cat-alimentacion".into(),
            nota: None,
        })
        .unwrap();
    }

    fn eventos(&self) -> Vec<EventoLibro> {
        AlmacenEventos::listar(&*self.servicios.almacen.lock().unwrap()).unwrap()
    }

    /// Lo que muestra la pantalla de cuentas: saldos y subtotales.
    fn pantalla_cuentas(&self) -> serde_json::Value {
        serde_json::to_value(cuentas::listar(&self.servicios).unwrap()).unwrap()
    }
}

fn assert_convergen(a: &Dispositivo, b: &Dispositivo) {
    assert_eq!(a.eventos(), b.eventos(), "los libros difieren");
    assert_eq!(a.pantalla_cuentas(), b.pantalla_cuentas());
}

fn repo_bare(raiz: &Path) -> String {
    let remoto = raiz.join("remoto.git");
    git2::Repository::init_bare(&remoto).unwrap();
    remoto.to_string_lossy().into_owned()
}

/// El flujo 2.8 de la especificación sobre un destino ya configurado.
fn flujo_dos_dispositivos(tmp: &TempDir, tipo: &str, destino: &str) {
    let laptop = Dispositivo::nuevo(tmp.path(), "laptop");
    let telefono = Dispositivo::nuevo(tmp.path(), "telefono");
    laptop.configurar(tipo, destino, FRASE).unwrap();
    telefono.configurar(tipo, destino, FRASE).unwrap();

    // Cada uno registra lo suyo sin conexión.
    let efectivo = laptop.crear_cuenta("Efectivo", "USD", "100.00");
    laptop.gasto(&efectivo, "10.00");
    let bolivares = telefono.crear_cuenta("Bolívares", "VES", "5000.00");
    telefono.gasto(&bolivares, "300.00");

    let r = laptop.sincronizar().unwrap();
    assert_eq!((r.enviados, r.recibidos), (2, 0));
    assert!(r.ultima_sincronizacion.is_some());

    let r = telefono.sincronizar().unwrap();
    assert_eq!((r.enviados, r.recibidos), (2, 2));

    let r = laptop.sincronizar().unwrap();
    assert_eq!((r.enviados, r.recibidos), (0, 2));
    assert_convergen(&laptop, &telefono);
    assert_eq!(laptop.eventos().len(), 4);

    // Los dos registran algo antes de volver a sincronizar: en Git el
    // segundo en publicar tiene que integrar lo del primero.
    laptop.gasto(&efectivo, "5.50");
    telefono.gasto(&bolivares, "120.00");
    telefono.gasto(&efectivo, "1.25");
    assert_eq!(telefono.sincronizar().unwrap().enviados, 2);
    let r = laptop.sincronizar().unwrap();
    assert_eq!((r.enviados, r.recibidos), (1, 2));
    assert_eq!(telefono.sincronizar().unwrap().recibidos, 1);
    assert_convergen(&laptop, &telefono);

    // Reabrir la app y volver a sincronizar no duplica ni reenvía nada.
    let laptop = laptop.reabrir();
    let telefono = telefono.reabrir();
    for d in [&laptop, &telefono] {
        let r = d.sincronizar().unwrap();
        assert_eq!((r.enviados, r.recibidos), (0, 0), "{}", d.nombre);
        assert!(r.rechazados.is_empty());
    }
    assert_convergen(&laptop, &telefono);
    assert_eq!(laptop.eventos().len(), 7);

    let saldos = laptop.pantalla_cuentas();
    let saldo = |id: &str| {
        saldos["cuentas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()["saldo"]
            .clone()
    };
    assert_eq!(saldo(&efectivo), "83.25");
    assert_eq!(saldo(&bolivares), "4580.00");
}

#[test]
fn dos_dispositivos_convergen_por_git() {
    let tmp = TempDir::new().unwrap();
    let remoto = repo_bare(tmp.path());
    flujo_dos_dispositivos(&tmp, "git", &remoto);
}

#[test]
fn dos_dispositivos_convergen_por_carpeta() {
    let tmp = TempDir::new().unwrap();
    let carpeta = tmp.path().join("compartida");
    std::fs::create_dir(&carpeta).unwrap();
    flujo_dos_dispositivos(&tmp, "carpeta", &carpeta.to_string_lossy());

    // En la carpeta solo hay lotes cifrados: nada del libro en claro.
    let lotes = walk(&carpeta);
    assert_eq!(lotes.len(), 4);
    for entrada in lotes {
        let contenido = std::fs::read(&entrada).unwrap();
        let texto = String::from_utf8_lossy(&contenido);
        assert!(texto.starts_with("{\"formato\":\"cuentas-claras-cifrado\""));
        assert!(!texto.contains("Efectivo") && !texto.contains("cat-alimentacion"));
    }
}

fn walk(carpeta: &Path) -> Vec<PathBuf> {
    let mut archivos = Vec::new();
    for entrada in std::fs::read_dir(carpeta).unwrap() {
        let ruta = entrada.unwrap().path();
        if ruta.is_dir() {
            archivos.extend(walk(&ruta));
        } else {
            archivos.push(ruta);
        }
    }
    archivos
}

#[test]
fn con_otra_frase_no_se_toca_el_libro_y_luego_se_recupera() {
    let tmp = TempDir::new().unwrap();
    let remoto = repo_bare(tmp.path());
    let laptop = Dispositivo::nuevo(tmp.path(), "laptop");
    let telefono = Dispositivo::nuevo(tmp.path(), "telefono");
    laptop.configurar("git", &remoto, FRASE).unwrap();
    telefono
        .configurar("git", &remoto, "otra frase distinta y larga")
        .unwrap();

    laptop.crear_cuenta("Efectivo", "USD", "100.00");
    laptop.sincronizar().unwrap();
    let cuenta_telefono = telefono.crear_cuenta("Ahorros", "USD", "20.00");
    let antes = telefono.eventos();

    let error = telefono.sincronizar().unwrap_err();
    assert_eq!(error.tipo, TipoErrorLibro::FraseIncorrecta);
    assert_eq!(telefono.eventos(), antes);

    // Con la frase correcta el lote que falló se vuelve a leer.
    telefono.configurar("git", &remoto, FRASE).unwrap();
    let r = telefono.sincronizar().unwrap();
    assert_eq!((r.enviados, r.recibidos), (1, 1));
    laptop.sincronizar().unwrap();
    assert_convergen(&laptop, &telefono);
    assert!(laptop.eventos().iter().any(
        |e| matches!(&e.datos, DatosEvento::CuentaCreada(c) if c.cuenta_id == cuenta_telefono)
    ));
}

#[test]
fn respaldo_cifrado_de_un_dispositivo_se_restaura_en_otro() {
    let tmp = TempDir::new().unwrap();
    let laptop = Dispositivo::nuevo(tmp.path(), "laptop");
    let nueva = Dispositivo::nuevo(tmp.path(), "laptop-nueva");
    let efectivo = laptop.crear_cuenta("Efectivo", "USD", "100.00");
    laptop.gasto(&efectivo, "10.00");
    let ruta = tmp.path().join("respaldo.ccl");

    let exportado = exportar(
        &laptop.servicios.almacen.lock().unwrap(),
        &ruta,
        true,
        Some(FRASE),
        &laptop.libro.parametros_kdf,
    )
    .unwrap();
    assert_eq!(exportado.eventos, 2);
    assert!(!String::from_utf8_lossy(&std::fs::read(&ruta).unwrap()).contains("Efectivo"));

    // Mala frase: error claro y el libro de destino no cambia.
    assert_eq!(
        texto_de_importacion(&ruta, Some("no es la frase correcta"))
            .unwrap_err()
            .tipo,
        TipoErrorLibro::FraseIncorrecta
    );

    let texto = texto_de_importacion(&ruta, Some(FRASE)).unwrap();
    let mut almacen = nueva.servicios.almacen.lock().unwrap();
    let informe = nucleo::importar_texto(&mut almacen, &texto).unwrap();
    assert_eq!((informe.nuevos, informe.existentes), (2, 0));
    let informe = nucleo::importar_texto(&mut almacen, &texto).unwrap();
    assert_eq!((informe.nuevos, informe.existentes), (0, 2));
    drop(almacen);
    assert_convergen(&laptop, &nueva);
}
