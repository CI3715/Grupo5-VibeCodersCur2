use chrono::{SecondsFormat, Utc};

use crate::aplicacion::puertos::Reloj;

/// Reloj real del servidor: el momento actual en UTC, RFC 3339
/// ("2026-11-11T15:00:00Z"), el formato que esperan el emisor de tokens y la
/// fecha de alta de los usuarios.
pub struct RelojSistema;

impl Reloj for RelojSistema {
    fn ahora(&self) -> String {
        Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::DateTime;

    #[test]
    fn ahora_es_rfc3339_en_utc() {
        let ahora = RelojSistema.ahora();

        assert!(ahora.ends_with('Z'), "{ahora}");
        assert!(DateTime::parse_from_rfc3339(&ahora).is_ok(), "{ahora}");
    }
}
