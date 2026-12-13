// Entrega 9, RNF-02: categorías, presupuestos y sugerencia son del libro
// personal. Sus comandos no pueden hacer peticiones HTTP ni escribir en el log
// datos que el usuario escribió (notas, texto de la sugerencia, nombres).
// La prueba en tiempo de ejecución del log está en
// `src/commands/categorias/logica.rs`.

use std::fs;
use std::path::Path;

/// Archivos con los comandos y el estado de la Entrega 9.
const ARCHIVOS: [&str; 5] = [
    "src/commands/categorias/mod.rs",
    "src/commands/categorias/logica.rs",
    "src/commands/presupuestos/mod.rs",
    "src/commands/presupuestos/logica.rs",
    "src/sugerencias.rs",
];

/// Funciones de `movimientos/logica.rs` que la Entrega 9 cambió.
const FUNCIONES: [(&str, &str); 2] = [
    ("src/commands/movimientos/logica.rs", "registrar"),
    ("src/commands/movimientos/logica.rs", "listar"),
];

/// Lo que haría falta para hablar con el servidor.
const RED: [&str; 7] = [
    "reqwest",
    "http",
    "ServiciosSesion",
    "ClienteSocial",
    "cliente_social",
    "ServiciosSincronizacion",
    "TcpStream",
];

#[test]
fn los_comandos_de_la_entrega_9_no_usan_la_red() {
    let hallazgos: Vec<String> = codigo_revisado()
        .into_iter()
        .filter(|(_, _, linea)| {
            let linea = quitar_comentario(linea);
            RED.iter().any(|palabra| linea.contains(palabra))
        })
        .map(|(archivo, numero, linea)| format!("{archivo}:{numero}: {}", linea.trim()))
        .collect();

    assert!(
        hallazgos.is_empty(),
        "categorías, presupuestos y sugerencia no salen del dispositivo:\n{}",
        hallazgos.join("\n")
    );
}

#[test]
fn los_logs_de_la_entrega_9_no_interpolan_datos() {
    let hallazgos: Vec<String> = codigo_revisado()
        .into_iter()
        .filter(|(_, _, linea)| {
            let linea = quitar_comentario(linea);
            linea.contains("log::") && linea.contains('{')
        })
        .map(|(archivo, numero, linea)| format!("{archivo}:{numero}: {}", linea.trim()))
        .collect();

    assert!(
        hallazgos.is_empty(),
        "un log aquí solo puede llevar texto fijo:\n{}",
        hallazgos.join("\n")
    );
}

/// (archivo, número de línea, línea) del código revisado, sin las pruebas.
fn codigo_revisado() -> Vec<(String, usize, String)> {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut lineas = Vec::new();

    for archivo in ARCHIVOS {
        let codigo = sin_pruebas(&leer(&raiz.join(archivo)));
        for (i, linea) in codigo.lines().enumerate() {
            lineas.push((archivo.to_string(), i + 1, linea.to_string()));
        }
    }
    for (archivo, funcion) in FUNCIONES {
        let codigo = leer(&raiz.join(archivo));
        let (inicio, cuerpo) = extraer_funcion(&codigo, funcion).unwrap_or_else(|| {
            panic!(
                "no está `fn {funcion}` en {archivo}; si cambió de nombre, actualiza esta prueba"
            )
        });
        for (i, linea) in cuerpo.lines().enumerate() {
            lineas.push((archivo.to_string(), inicio + i, linea.to_string()));
        }
    }
    lineas
}

fn leer(ruta: &Path) -> String {
    fs::read_to_string(ruta)
        .unwrap_or_else(|error| panic!("no se pudo leer {}: {error}", ruta.display()))
}

/// Corta en `#[cfg(test)]`: las pruebas sí pueden nombrar cosas prohibidas.
fn sin_pruebas(codigo: &str) -> String {
    match codigo.find("#[cfg(test)]") {
        Some(fin) => codigo[..fin].to_string(),
        None => codigo.to_string(),
    }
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
