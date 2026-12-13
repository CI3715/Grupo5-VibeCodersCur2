// INV-16 y RNF-01: lo que la app envia al servidor no lleva cuentas,
// movimientos, saldos ni tasas. Revisa el codigo que arma esas peticiones.

use std::fs;
use std::path::Path;

/// Raices prohibidas en campos, claves y tipos.
const PROHIBIDAS: [&str; 4] = ["cuenta", "movimiento", "saldo", "tasa"];

/// Archivos que arman lo que viaja al servidor.
const ARCHIVOS: [&str; 7] = [
    "src/commands/social/mod.rs",
    "src/commands/social/logica.rs",
    "src/commands/sesion/mod.rs",
    "src/commands/sesion/logica.rs",
    "src/adaptadores/cliente_social_http.rs",
    "src/sincronizacion/servidor.rs",
    "../../crates/aplicacion/src/puertos/cliente_social.rs",
];

/// Funciones de archivos mixtos que tambien arman peticiones.
const FUNCIONES: [(&str, &str); 1] = [("src/commands/sincronizacion/logica.rs", "cuerpo_gasto")];

#[test]
fn nada_del_libro_personal_viaja_al_servidor() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hallazgos = Vec::new();

    for archivo in ARCHIVOS {
        let codigo = leer(&raiz.join(archivo));
        hallazgos.extend(revisar(archivo, &codigo, 1));
    }
    for (archivo, funcion) in FUNCIONES {
        let codigo = leer(&raiz.join(archivo));
        let (inicio, cuerpo) = extraer_funcion(&codigo, funcion).unwrap_or_else(|| {
            panic!(
                "no esta `fn {funcion}` en {archivo}; si cambio de nombre, actualiza esta prueba"
            )
        });
        hallazgos.extend(revisar(archivo, &cuerpo, inicio));
    }

    assert!(
        hallazgos.is_empty(),
        "la app no puede enviar al servidor datos del libro personal:\n{}",
        hallazgos.join("\n")
    );
}

fn leer(ruta: &Path) -> String {
    fs::read_to_string(ruta)
        .unwrap_or_else(|error| panic!("no se pudo leer {}: {error}", ruta.display()))
}

/// Lineas de codigo (sin comentarios) que mencionan una raiz prohibida.
fn revisar(archivo: &str, codigo: &str, primera_linea: usize) -> Vec<String> {
    codigo
        .lines()
        .enumerate()
        .filter(|(_, linea)| {
            let codigo = quitar_comentario(linea).to_lowercase();
            PROHIBIDAS.iter().any(|raiz| codigo.contains(raiz))
        })
        .map(|(numero, linea)| format!("{archivo}:{}: {}", primera_linea + numero, linea.trim()))
        .collect()
}

fn quitar_comentario(linea: &str) -> &str {
    if linea.trim_start().starts_with("//") {
        return "";
    }
    linea.split(" //").next().unwrap_or(linea)
}

/// Desde `fn nombre(` hasta la `}` que la cierra en la columna 0.
fn extraer_funcion(codigo: &str, nombre: &str) -> Option<(usize, String)> {
    let lineas: Vec<&str> = codigo.lines().collect();
    let firma = format!("fn {nombre}(");
    let inicio = lineas.iter().position(|linea| linea.contains(&firma))?;
    let fin = inicio + lineas[inicio..].iter().position(|linea| *linea == "}")?;
    Some((inicio + 1, lineas[inicio..=fin].join("\n")))
}

#[test]
fn detecta_campos_del_libro_personal() {
    let codigo = r#"
let cuerpo = json!({ "concepto": c, "cuenta_id": id });
pub struct Envio { pub saldo: String }
let lote = json!({ "Movimientos": [], "tasa_usada": "36.5" });
"#;

    let hallazgos = revisar("ejemplo.rs", codigo, 1);

    assert_eq!(hallazgos.len(), 3, "{hallazgos:#?}");
    assert!(
        hallazgos[0].starts_with("ejemplo.rs:2: "),
        "{}",
        hallazgos[0]
    );
}

#[test]
fn ignora_comentarios_y_campos_permitidos() {
    let codigo = r#"
// Nunca viajan cuentas ni saldos
/// Sin movimientos ni tasas
let cuerpo = json!({ "concepto": c, "monto": m }); // ni la cuenta elegida
let url = "http://127.0.0.1:8000/grupos";
"#;

    assert!(revisar("ejemplo.rs", codigo, 1).is_empty());
}

#[test]
fn extrae_solo_la_funcion_pedida() {
    let codigo =
        "fn otra() {\n    let cuenta = 1;\n}\n\nfn cuerpo_gasto(x: u8) -> u8 {\n    x\n}\n";

    let (inicio, cuerpo) = extraer_funcion(codigo, "cuerpo_gasto").unwrap();

    assert_eq!(inicio, 5);
    assert_eq!(cuerpo, "fn cuerpo_gasto(x: u8) -> u8 {\n    x\n}");
    assert!(extraer_funcion(codigo, "no_existe").is_none());
}
