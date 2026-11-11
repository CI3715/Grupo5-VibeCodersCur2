// RNF-08: ningun calculo de dinero usa coma flotante.

use std::fs;
use std::path::Path;

#[test]
fn la_division_no_usa_coma_flotante() {
    let mut hallazgos = Vec::new();
    revisar(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut hallazgos,
    );

    assert!(
        hallazgos.is_empty(),
        "la division no puede usar coma flotante:\n{}",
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
                let usa_flotante = linea
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .any(|palabra| palabra.contains("f32") || palabra.contains("f64"));
                if usa_flotante {
                    hallazgos.push(format!(
                        "{}:{}: {}",
                        ruta.display(),
                        numero + 1,
                        linea.trim()
                    ));
                }
            }
        }
    }
}
