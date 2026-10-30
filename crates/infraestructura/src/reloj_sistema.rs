use aplicacion::puertos::Reloj;
use chrono::{DateTime, FixedOffset, Utc};

const DESFASE_VENEZUELA_SEGUNDOS: i32 = 4 * 60 * 60;

pub struct RelojSistema;

impl Reloj for RelojSistema {
    fn ahora(&self) -> String {
        Utc::now().to_rfc3339()
    }

    fn hoy(&self) -> String {
        ahora_en_venezuela(Utc::now()).date_naive().to_string()
    }
}

fn ahora_en_venezuela(ahora_utc: DateTime<Utc>) -> DateTime<FixedOffset> {
    let zona_venezuela = FixedOffset::west_opt(DESFASE_VENEZUELA_SEGUNDOS)
        .expect("UTC-04:00 es un desfase horario válido");
    ahora_utc.with_timezone(&zona_venezuela)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn hoy_es_la_fecha_de_venezuela_en_formato_aaaa_mm_dd() {
        let hoy = RelojSistema.hoy();

        assert_eq!(hoy.len(), 10);
        assert!(NaiveDate::parse_from_str(&hoy, "%Y-%m-%d").is_ok(), "{hoy}");
    }

    #[test]
    fn convierte_a_la_fecha_de_venezuela_antes_de_la_medianoche_utc() {
        let instante_utc = DateTime::parse_from_rfc3339("2026-10-30T00:15:00Z")
            .expect("el instante debe ser RFC 3339")
            .with_timezone(&Utc);

        assert_eq!(
            ahora_en_venezuela(instante_utc).date_naive().to_string(),
            "2026-10-29"
        );
    }
}
