//! Genera una copia de respaldo de demostración para la Entrega 10: 14
//! meses de datos, varias monedas, y un mes sin tasa EUR→VES a propósito.
//!
//! Reusa el código real de exportación de la app
//! (`cliente_cuentas_claras_lib::commands::libro::exportar`), no uno
//! paralelo: el formato de los archivos generados es exactamente el que
//! produce la app al exportar desde la interfaz.
//!
//! Uso (desde cualquier carpeta del repositorio):
//! ```bash
//! cargo run --example generar_demo -p cliente_cuentas_claras
//! ```
//!
//! Escribe en `demo-entrega-10/` en la raíz del repositorio (ignorada por
//! git, ver `.gitignore`):
//! - `libro-demo.jsonl`: copia sin cifrar, para inspeccionar o importar
//!   directamente.
//! - `libro-demo.cifrado`: copia cifrada con los parámetros de KDF reales
//!   de la app (`ParametrosKdf::RECOMENDADOS`), con la frase de paso
//!   documentada abajo.

use std::path::PathBuf;

use cifrado::ParametrosKdf;
use cliente_cuentas_claras_lib::commands::libro::exportar;
use cliente_cuentas_claras_lib::herramientas::generar_demo::construir_libro_demo;

/// Semilla fija: mismo escenario (montos, categorías, notas) en cada
/// corrida. Las fechas de negocio sí son relativas a "hoy".
const SEMILLA: u64 = 20261205;
const MESES_ATRAS: u32 = 14;

/// Frase de paso de la copia cifrada de demostración. Documentada aquí a
/// propósito: esto es un dato de demo descartable, no un secreto real.
pub const FRASE_DEMO: &str = "demo-cuentas-claras-entrega-10";

fn main() {
    let (almacen, resumen) = construir_libro_demo(SEMILLA, MESES_ATRAS);

    let directorio_salida = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../demo-entrega-10");
    std::fs::create_dir_all(&directorio_salida).expect("crear demo-entrega-10/");
    // Ahora que existe, canonicalize() puede limpiar los ".." para que el
    // mensaje final muestre una ruta legible.
    let directorio_salida = directorio_salida
        .canonicalize()
        .unwrap_or(directorio_salida);

    let ruta_clara = directorio_salida.join("libro-demo.jsonl");
    let ruta_cifrada = directorio_salida.join("libro-demo.cifrado");

    let dto_claro = exportar(
        &almacen,
        &ruta_clara,
        false,
        None,
        &ParametrosKdf::RECOMENDADOS,
    )
    .expect("exportar la copia sin cifrar");
    let dto_cifrada = exportar(
        &almacen,
        &ruta_cifrada,
        true,
        Some(FRASE_DEMO),
        &ParametrosKdf::RECOMENDADOS,
    )
    .expect("exportar la copia cifrada");

    println!(
        "Libro de demostración generado en {}",
        directorio_salida.display()
    );
    println!(
        "  - {}: {} eventos",
        ruta_clara.display(),
        dto_claro.eventos
    );
    println!(
        "  - {}: {} eventos (frase: \"{FRASE_DEMO}\")",
        ruta_cifrada.display(),
        dto_cifrada.eventos
    );
    println!(
        "Meses cubiertos: {} a {}",
        resumen.meses_cubiertos.first().unwrap(),
        resumen.meses_cubiertos.last().unwrap()
    );
    println!(
        "Mes SIN tasa EUR->VES (a propósito): {} — la cuenta EUR ({}) tiene movimientos ese mes, \
         así que el informe de ese mes debe marcarlo como tasa faltante.",
        resumen.mes_sin_tasa_eur, resumen.cuenta_eur_id
    );
}
