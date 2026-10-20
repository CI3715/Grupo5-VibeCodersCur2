//! Raíz de composición: el único lugar donde se eligen las implementaciones
//! reales de los puertos del crate `aplicacion` y se arman al iniciar la app.
//! Los comandos Tauri reciben estas piezas ya construidas y solo llaman a los
//! casos de uso.

use std::path::Path;
use std::sync::Mutex;

use aplicacion::fakes::IdentificadorDispositivoFalso;
use infraestructura::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen, ruta_base_datos};
use infraestructura::{GeneradorIdsUuid, RelojSistema};

pub struct Servicios {
    /// SQLite no admite escrituras simultáneas desde varios hilos con la misma
    /// conexión; el `Mutex` hace que los comandos la usen de a uno.
    pub almacen: Mutex<AlmacenEventosSqlite>,
    pub reloj: RelojSistema,
    pub generador_ids: GeneradorIdsUuid,
    // TEMPORAL: se reemplaza por el identificador real (se genera una vez y se
    // guarda) cuando esté en `infraestructura`.
    pub dispositivo: IdentificadorDispositivoFalso,
}

impl Servicios {
    /// Abre (o crea) la base `cuentas-claras.db` dentro de `directorio_datos`,
    /// que en la app es el `app_data_dir` de Tauri.
    pub fn abrir(directorio_datos: &Path) -> Result<Self, ErrorAlmacen> {
        let ruta = ruta_base_datos(directorio_datos)?;
        log::info!("Base de datos: {}", ruta.display());

        Ok(Self::con_almacen(AlmacenEventosSqlite::abrir(&ruta)?))
    }

    #[cfg(test)]
    pub fn en_memoria() -> Self {
        Self::con_almacen(AlmacenEventosSqlite::en_memoria().unwrap())
    }

    fn con_almacen(almacen: AlmacenEventosSqlite) -> Self {
        Self {
            almacen: Mutex::new(almacen),
            reloj: RelojSistema,
            generador_ids: GeneradorIdsUuid,
            dispositivo: IdentificadorDispositivoFalso::nuevo("dispositivo-local"),
        }
    }
}
