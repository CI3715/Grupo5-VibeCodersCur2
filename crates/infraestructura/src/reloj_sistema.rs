use aplicacion::puertos::Reloj;
use chrono::{Local, Utc};

pub struct RelojSistema;

impl Reloj for RelojSistema {
    fn ahora(&self) -> String {
        Utc::now().to_rfc3339()
    }

    // Fecha en la zona horaria del sistema, no en UTC
    fn hoy(&self) -> String {
        Local::now().date_naive().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn hoy_es_la_fecha_local_en_formato_aaaa_mm_dd() {
        let hoy = RelojSistema.hoy();

        assert_eq!(hoy.len(), 10);
        assert!(NaiveDate::parse_from_str(&hoy, "%Y-%m-%d").is_ok(), "{hoy}");
    }
}
