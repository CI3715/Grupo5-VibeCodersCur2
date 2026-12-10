//! Prueba de aptitud de la regla de dependencia (ADR 0001 y ADR 0009).
//!
//! `dominio` y `aplicacion` son el núcleo: no pueden depender, ni directa ni
//! indirectamente, de la base de datos, de Tauri, de la red ni de Git. Esas
//! piezas viven en los adaptadores (`infraestructura`, la app y el servidor).
//!
//! La prueba lee el `Cargo.lock` del workspace y recorre las dependencias de
//! cada crate del núcleo hasta el final. Si alguien agrega, por ejemplo,
//! `rusqlite` a `aplicacion`, el lock cambia y esta prueba falla.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Crates que el núcleo nunca puede alcanzar.
const PROHIBIDOS: &[&str] = &[
    // Base de datos
    "rusqlite",
    "libsqlite3-sys",
    "sqlx",
    // Interfaz y contenedor
    "tauri",
    "wry",
    // Red
    "reqwest",
    "hyper",
    "axum",
    "tokio",
    // Git y secretos del sistema
    "git2",
    "libgit2-sys",
    "keyring",
    // Las capas de afuera
    "infraestructura",
    "cliente_cuentas_claras",
    "serv_cuentas_claras",
];

/// Lee el `Cargo.lock` y devuelve, por nombre de paquete, los nombres de sus
/// dependencias. Si hay varias versiones de un paquete, junta las de todas.
fn grafo_del_lock() -> BTreeMap<String, BTreeSet<String>> {
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let texto = std::fs::read_to_string(&ruta)
        .unwrap_or_else(|e| panic!("no se pudo leer {}: {e}", ruta.display()));

    let mut grafo: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for bloque in texto.split("[[package]]").skip(1) {
        let mut nombre = None;
        let mut dependencias = BTreeSet::new();
        let mut en_dependencias = false;
        for linea in bloque.lines().map(str::trim) {
            if let Some(valor) = linea.strip_prefix("name = ") {
                nombre = Some(valor.trim_matches('"').to_string());
            } else if let Some(resto) = linea.strip_prefix("dependencies = [") {
                en_dependencias = !linea.ends_with(']');
                // Lista en una sola línea: dependencies = ["a", "b"]
                for parte in resto.split(',') {
                    if let Some(dep) = nombre_de_dependencia(parte) {
                        dependencias.insert(dep);
                    }
                }
            } else if en_dependencias {
                if linea.starts_with(']') {
                    en_dependencias = false;
                } else if let Some(dep) = nombre_de_dependencia(linea) {
                    dependencias.insert(dep);
                }
            }
        }
        if let Some(nombre) = nombre {
            grafo.entry(nombre).or_default().extend(dependencias);
        }
    }
    grafo
}

/// `"serde 1.0.228 (registry+...)",` → `serde`.
fn nombre_de_dependencia(texto: &str) -> Option<String> {
    let limpio = texto
        .trim()
        .trim_end_matches(']')
        .trim()
        .trim_end_matches(',');
    let limpio = limpio.trim().trim_matches('"');
    let nombre = limpio.split_whitespace().next()?;
    (!nombre.is_empty()).then(|| nombre.to_string())
}

/// Todos los paquetes que `raiz` alcanza, sin contarse a sí mismo.
fn alcanzables(grafo: &BTreeMap<String, BTreeSet<String>>, raiz: &str) -> BTreeSet<String> {
    let mut vistos = BTreeSet::new();
    let mut pendientes: Vec<&str> = grafo
        .get(raiz)
        .unwrap_or_else(|| panic!("{raiz} no está en el Cargo.lock"))
        .iter()
        .map(String::as_str)
        .collect();
    while let Some(actual) = pendientes.pop() {
        if vistos.insert(actual.to_string())
            && let Some(siguientes) = grafo.get(actual)
        {
            pendientes.extend(siguientes.iter().map(String::as_str));
        }
    }
    vistos
}

fn revisar(crate_del_nucleo: &str) {
    let grafo = grafo_del_lock();
    let alcanza = alcanzables(&grafo, crate_del_nucleo);
    let violaciones: Vec<&str> = PROHIBIDOS
        .iter()
        .copied()
        .filter(|p| alcanza.contains(*p))
        .collect();
    assert!(
        violaciones.is_empty(),
        "`{crate_del_nucleo}` depende de {violaciones:?}. El núcleo no puede usar base de datos, \
         Tauri, red ni Git: eso va en un adaptador detrás de un puerto (ADR 0009)."
    );
}

#[test]
fn el_dominio_no_depende_de_adaptadores() {
    revisar("dominio");
}

#[test]
fn la_aplicacion_no_depende_de_adaptadores() {
    revisar("aplicacion");
}

#[test]
fn la_prueba_ve_las_dependencias_reales() {
    // Si el lector del lock se rompe y no encuentra nada, las dos pruebas de
    // arriba pasarían sin revisar. Esta comprueba que sí ve el grafo.
    let grafo = grafo_del_lock();
    let del_dominio = alcanzables(&grafo, "dominio");
    assert!(del_dominio.contains("rust_decimal"));
    assert!(alcanzables(&grafo, "aplicacion").contains("dominio"));
    // Y que un adaptador sí alcanza lo prohibido.
    assert!(alcanzables(&grafo, "infraestructura").contains("rusqlite"));
}
