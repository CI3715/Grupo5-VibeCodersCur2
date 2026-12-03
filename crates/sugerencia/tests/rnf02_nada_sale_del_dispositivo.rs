// RNF-02, INV-16: la sugerencia no puede usar red ni salir del proceso (ADR 0004)

use std::fs;
use std::path::Path;
use std::process::Command;

/// Red, procesos externos, Tauri y SQLite.
const PROHIBIDAS: &[&str] = &[
    "net",
    "TcpStream",
    "TcpListener",
    "UdpSocket",
    "ToSocketAddrs",
    "process",
    "Command",
    "extern",
    "reqwest",
    "hyper",
    "ureq",
    "curl",
    "tokio",
    "tauri",
    "rusqlite",
];

#[test]
fn el_crate_no_tiene_dependencias() {
    let salida = Command::new(env!("CARGO"))
        .args(["tree", "-p", "sugerencia", "-e", "normal,build"])
        .args(["--prefix", "none", "--frozen"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    assert!(
        salida.status.success(),
        "cargo tree fallo: {}",
        String::from_utf8_lossy(&salida.stderr)
    );

    // La primera linea es el propio crate
    let arbol = String::from_utf8(salida.stdout).unwrap();
    let dependencias: Vec<&str> = arbol.lines().skip(1).filter(|l| !l.is_empty()).collect();

    assert!(
        dependencias.is_empty(),
        "el crate sugerencia no puede tener dependencias (ADR 0004):\n{}",
        dependencias.join("\n")
    );
}

#[test]
fn el_codigo_no_usa_red_ni_procesos() {
    let mut hallazgos = Vec::new();
    revisar(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut hallazgos,
    );

    assert!(
        hallazgos.is_empty(),
        "la sugerencia no puede usar red ni procesos:\n{}",
        hallazgos.join("\n")
    );
}

fn revisar(carpeta: &Path, hallazgos: &mut Vec<String>) {
    for entrada in fs::read_dir(carpeta).unwrap() {
        let ruta = entrada.unwrap().path();
        if ruta.is_dir() {
            revisar(&ruta, hallazgos);
        } else if ruta.extension().is_some_and(|ext| ext == "rs") {
            let codigo = fs::read_to_string(&ruta).unwrap();
            for (numero, linea) in codigo.lines().enumerate() {
                let prohibida = linea
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .find(|palabra| PROHIBIDAS.contains(palabra));
                if let Some(palabra) = prohibida {
                    hallazgos.push(format!(
                        "{}:{}: {palabra}: {}",
                        ruta.display(),
                        numero + 1,
                        linea.trim()
                    ));
                }
            }
        }
    }
}
