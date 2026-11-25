// Datos compartidos por las pruebas del cifrado
use cifrado::ParametrosKdf;

pub const FRASE: &str = "caballo bateria grapa";

/// Exportacion en claro con el formato del libro (Entrega 8).
pub const LIBRO: &str = r#"{"formato":"cuentas-claras-libro","version":1,"exportado_en":"2026-11-25T14:00:00Z","eventos":2}
{"id":"e-1","tipo":"CuentaCreada","registrado_en":"2026-11-20T10:00:00Z","dispositivo":"laptop","datos":{"cuenta_id":"c-1","nombre":"Efectivo","tipo":"efectivo","moneda":"USD","saldo_inicial":"151.67"}}
{"id":"e-2","tipo":"MovimientoRegistrado","registrado_en":"2026-11-21T12:30:00Z","dispositivo":"laptop","datos":{"movimiento_id":"m-1","cuenta_id":"c-1","tipo":"gasto","monto":"20.00","fecha":"2026-11-21","categoria_id":"cat-1","nota":"Almuerzo con café"}}
"#;

/// Argon2 real es lento: en pruebas, el minimo.
pub fn baratos() -> ParametrosKdf {
    ParametrosKdf::nuevos(8, 1, 1).unwrap()
}

/// Cabecera en claro (primera linea) como JSON.
pub fn cabecera(archivo: &[u8]) -> serde_json::Value {
    let fin = archivo.iter().position(|&b| b == b'\n').unwrap();
    serde_json::from_slice(&archivo[..fin]).unwrap()
}
