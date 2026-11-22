//! Forma de `GET /cambios?desde=<cursor>` tal como la acordamos en el
//! contrato de la Entrega 7:
//!
//! ```text
//! 200 { eventos: [{ id, posicion, tipo, datos }], cursor, hay_mas }
//! ```
//!
//! Se acepta también `cambios` como nombre de la lista, y `datos` como objeto
//! JSON o como texto con JSON adentro: se normaliza siempre a objeto. El
//! servidor hoy manda `eventos` con `datos` como objeto.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Ruta de la consulta, con el cursor ya puesto.
pub fn ruta_cambios(desde: i64) -> String {
    format!("/cambios?desde={desde}")
}

/// Una página de `GET /cambios`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LoteRemoto {
    #[serde(alias = "cambios")]
    pub eventos: Vec<CambioRemoto>,
    pub cursor: i64,
    pub hay_mas: bool,
}

/// Un evento del registro de cambios del servidor. `id` nunca cambia: es lo
/// que la app guarda como `origen_id` para no aplicar dos veces lo mismo.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CambioRemoto {
    pub id: String,
    pub posicion: i64,
    pub tipo: String,
    #[serde(default, deserialize_with = "datos_como_objeto")]
    pub datos: Value,
}

fn datos_como_objeto<'de, D: Deserializer<'de>>(d: D) -> Result<Value, D::Error> {
    let valor = Value::deserialize(d)?;
    Ok(match valor {
        Value::String(texto) => serde_json::from_str(&texto).unwrap_or(Value::String(texto)),
        otro => otro,
    })
}

/// Interpreta el cuerpo de la respuesta.
pub fn leer_lote(cuerpo: &str) -> Result<LoteRemoto, serde_json::Error> {
    serde_json::from_str(cuerpo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn lee_el_contrato_acordado() {
        let lote = leer_lote(
            r#"{
                "eventos": [{
                    "id": "c-1", "posicion": 7, "tipo": "ParteDeGastoDeGrupo",
                    "datos": { "grupo_id": "g-1", "grupo_nombre": "Viaje", "gasto_id": "e-1",
                               "concepto": "Cena", "fecha": "2026-11-11", "moneda": "USD",
                               "monto": "33.33", "con_residuo": false }
                }],
                "cursor": 7, "hay_mas": false
            }"#,
        )
        .unwrap();

        assert_eq!(lote.cursor, 7);
        assert!(!lote.hay_mas);
        assert_eq!(lote.eventos[0].id, "c-1");
        assert_eq!(lote.eventos[0].datos["grupo_id"], json!("g-1"));
        assert_eq!(lote.eventos[0].datos["monto"], json!("33.33"));
    }

    #[test]
    fn acepta_cambios_como_nombre_de_la_lista_y_datos_en_texto() {
        let lote = leer_lote(
            r#"{ "cambios": [{ "id": "c-2", "posicion": 3, "tipo": "ParteDeGastoDeGrupo",
                               "datos": "{\"grupo_id\":\"g-9\",\"monto\":\"10.00\"}" }],
                 "cursor": 3, "hay_mas": true }"#,
        )
        .unwrap();

        assert_eq!(lote.eventos[0].datos["grupo_id"], json!("g-9"));
        assert!(lote.hay_mas);
    }

    #[test]
    fn un_tipo_desconocido_se_lee_sin_fallar() {
        let lote = leer_lote(
            r#"{ "eventos": [{ "id": "c-3", "posicion": 4, "tipo": "AlgoDelFuturo",
                               "datos": { "lo_que_sea": [1, 2] } }],
                 "cursor": 4, "hay_mas": false }"#,
        )
        .unwrap();

        assert_eq!(lote.eventos[0].tipo, "AlgoDelFuturo");
        assert_eq!(lote.eventos[0].datos.get("grupo_id"), None);
    }

    #[test]
    fn la_ruta_lleva_el_cursor() {
        assert_eq!(ruta_cambios(0), "/cambios?desde=0");
        assert_eq!(ruta_cambios(142), "/cambios?desde=142");
    }
}
