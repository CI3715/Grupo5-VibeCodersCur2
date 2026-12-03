use std::collections::HashMap;

use chrono::NaiveDate;

use crate::puertos::{DatosEvento, EventoLibro};

/// Presupuesto que está vigente para una categoría
/// durante el mes consultado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresupuestoVigente {
    pub categoria_id: String,
    pub limite: String,
    pub moneda: String,
    pub umbral: String,
    pub desde_mes: String,
}

fn mes_valido(mes: &str) -> bool {
    mes.len() == 7
        && mes.as_bytes()[4] == b'-'
        && NaiveDate::parse_from_str(&format!("{mes}-01"), "%Y-%m-%d").is_ok()
}

/// Obtiene el mes desde el cual aplica un cambio.
///
/// En PresupuestoQuitado antiguos, que no contienen
/// desde_mes, usamos el mes de registro del evento.
fn mes_del_cambio(evento: &EventoLibro) -> Option<&str> {
    let mes = match &evento.datos {
        DatosEvento::PresupuestoDefinido(datos) => datos.desde_mes.as_str(),

        DatosEvento::PresupuestoQuitado(datos) => datos
            .desde_mes
            .as_deref()
            .or_else(|| evento.momento.get(..7))?,

        _ => return None,
    };

    mes_valido(mes).then_some(mes)
}

/// Reconstruye los presupuestos vigentes para un mes.
///
/// No depende del orden de inserción en SQLite ni
/// del orden en que llegaron los eventos sincronizados.
pub fn proyectar_presupuestos(
    eventos: &[EventoLibro],
    mes: &str,
) -> HashMap<String, PresupuestoVigente> {
    let mut vigentes = HashMap::new();

    if !mes_valido(mes) {
        return vigentes;
    }

    // Consideramos solamente los cambios que ya son
    // aplicables al mes consultado.
    let mut cambios: Vec<(&str, &EventoLibro)> = eventos
        .iter()
        .filter_map(|evento| {
            let desde_mes = mes_del_cambio(evento)?;

            if desde_mes <= mes {
                Some((desde_mes, evento))
            } else {
                None
            }
        })
        .collect();

    // Primero manda el mes de vigencia.
    //
    // Para varios cambios con el mismo desde_mes,
    // resolvemos por el orden determinista de la
    // Entrega 8: momento, dispositivo e id.
    cambios.sort_by(|(mes_a, a), (mes_b, b)| {
        mes_a
            .cmp(mes_b)
            .then_with(|| a.momento.cmp(&b.momento))
            .then_with(|| a.dispositivo_origen.cmp(&b.dispositivo_origen))
            .then_with(|| a.id.cmp(&b.id))
    });

    for (desde_mes, evento) in cambios {
        match &evento.datos {
            DatosEvento::PresupuestoDefinido(datos) => {
                vigentes.insert(
                    datos.categoria_id.clone(),
                    PresupuestoVigente {
                        categoria_id: datos.categoria_id.clone(),
                        limite: datos.limite.clone(),
                        moneda: datos.moneda.clone(),
                        umbral: datos.umbral.clone(),
                        desde_mes: desde_mes.to_string(),
                    },
                );
            }

            DatosEvento::PresupuestoQuitado(datos) => {
                vigentes.remove(&datos.categoria_id);
            }

            _ => {}
        }
    }

    vigentes
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominio::libro::{PresupuestoDefinido, PresupuestoQuitado};

    fn evento(id: &str, momento: &str, dispositivo: &str, datos: DatosEvento) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: momento.to_string(),
            dispositivo_origen: dispositivo.to_string(),
            datos,
        }
    }

    fn definir(id: &str, limite: &str, desde_mes: &str, momento: &str) -> EventoLibro {
        evento(
            id,
            momento,
            "laptop",
            DatosEvento::PresupuestoDefinido(PresupuestoDefinido {
                categoria_id: "cat-alimentacion".to_string(),
                limite: limite.to_string(),
                moneda: "VES".to_string(),
                umbral: "0.8".to_string(),
                desde_mes: desde_mes.to_string(),
            }),
        )
    }

    fn quitar(id: &str, desde_mes: Option<&str>, momento: &str) -> EventoLibro {
        evento(
            id,
            momento,
            "laptop",
            DatosEvento::PresupuestoQuitado(PresupuestoQuitado {
                categoria_id: "cat-alimentacion".to_string(),
                desde_mes: desde_mes.map(str::to_string),
            }),
        )
    }

    #[test]
    fn mantiene_limites_historicos() {
        let eventos = vec![
            definir("p-1", "60000.00", "2026-11", "2026-11-01T10:00:00Z"),
            definir("p-2", "75000.00", "2026-12", "2026-12-01T10:00:00Z"),
        ];

        let noviembre = proyectar_presupuestos(&eventos, "2026-11");

        let diciembre = proyectar_presupuestos(&eventos, "2026-12");

        assert_eq!(noviembre["cat-alimentacion"].limite, "60000.00");
        assert_eq!(diciembre["cat-alimentacion"].limite, "75000.00");

        assert!(proyectar_presupuestos(&eventos, "2026-10").is_empty());
    }

    #[test]
    fn quitar_presupuesto_no_borra_meses_anteriores() {
        let eventos = vec![
            definir("p-1", "60000.00", "2026-11", "2026-11-01T10:00:00Z"),
            quitar("p-2", Some("2026-12"), "2026-12-01T10:00:00Z"),
        ];

        assert!(proyectar_presupuestos(&eventos, "2026-11").contains_key("cat-alimentacion"));

        assert!(!proyectar_presupuestos(&eventos, "2026-12").contains_key("cat-alimentacion"));

        assert!(!proyectar_presupuestos(&eventos, "2027-01").contains_key("cat-alimentacion"));
    }

    #[test]
    fn el_resultado_no_depende_del_orden_de_llegada() {
        let primero = definir("p-1", "60000.00", "2026-11", "2026-11-01T10:00:00Z");

        let segundo = definir("p-2", "65000.00", "2026-11", "2026-11-02T10:00:00Z");

        let normal = proyectar_presupuestos(&[primero.clone(), segundo.clone()], "2026-11");

        let invertido = proyectar_presupuestos(&[segundo, primero], "2026-11");

        assert_eq!(normal, invertido);
        assert_eq!(normal["cat-alimentacion"].limite, "65000.00");
    }

    #[test]
    fn quitar_antiguo_sin_desde_mes_usa_mes_de_registro() {
        let eventos = vec![
            definir("p-1", "60000.00", "2026-11", "2026-11-01T10:00:00Z"),
            quitar("p-2", None, "2026-12-03T10:00:00Z"),
        ];

        assert!(proyectar_presupuestos(&eventos, "2026-11").contains_key("cat-alimentacion"));

        assert!(proyectar_presupuestos(&eventos, "2026-12").is_empty());
    }

    #[test]
    fn un_cambio_con_mes_posterior_no_afecta_al_anterior() {
        // El cambio para diciembre se registró antes
        // que el cambio que empieza en noviembre.
        let eventos = vec![
            definir("p-diciembre", "75000.00", "2026-12", "2026-11-01T10:00:00Z"),
            definir("p-noviembre", "60000.00", "2026-11", "2026-11-02T10:00:00Z"),
        ];

        let noviembre = proyectar_presupuestos(&eventos, "2026-11");

        let diciembre = proyectar_presupuestos(&eventos, "2026-12");

        assert_eq!(noviembre["cat-alimentacion"].limite, "60000.00");
        assert_eq!(diciembre["cat-alimentacion"].limite, "75000.00");
    }
}
