use aplicacion::puertos::GeneradorIds;
use uuid::Uuid;

pub struct GeneradorIdsUuid;

impl GeneradorIds for GeneradorIdsUuid {
    fn generar(&self) -> String {
        Uuid::new_v4().to_string()
    }
}
