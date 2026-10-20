use aplicacion::puertos::Reloj;
use chrono::Utc;

pub struct RelojSistema;

impl Reloj for RelojSistema {
    fn ahora(&self) -> String {
        Utc::now().to_rfc3339()
    }
}
