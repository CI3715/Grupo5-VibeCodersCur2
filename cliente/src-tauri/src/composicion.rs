//! Raíz de composición: el único lugar donde se eligen las implementaciones
//! reales de los puertos del crate `aplicacion` y se arman al iniciar la app.
//! Los comandos Tauri reciben estas piezas ya construidas y solo llaman a los
//! casos de uso.

use std::path::Path;
use std::sync::Mutex;

use infraestructura::identificador_dispositivo::IdentificadorDispositivoArchivo;
use infraestructura::sqlite_eventos::{AlmacenEventosSqlite, ruta_base_datos};
use infraestructura::{GeneradorIdsUuid, RelojSistema};

use crate::adaptadores::{AlmacenSesionKeyring, ClienteSocialHttp};

pub struct Servicios {
    /// SQLite no admite escrituras simultáneas desde varios hilos con la misma
    /// conexión; el `Mutex` hace que los comandos la usen de a uno.
    pub almacen: Mutex<AlmacenEventosSqlite>,
    pub reloj: RelojSistema,
    pub generador_ids: GeneradorIdsUuid,
    pub dispositivo: IdentificadorDispositivoArchivo,
}

impl Servicios {
    /// Abre (o crea) la base `cuentas-claras.db` dentro de `directorio_datos`,
    /// que en la app es el `app_data_dir` de Tauri. Tambien inicializa
    /// el identificador de dispositivo persistente.
    pub fn abrir(directorio_datos: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let ruta = ruta_base_datos(directorio_datos)?;
        log::info!("Base de datos: {}", ruta.display());

        let almacen = AlmacenEventosSqlite::abrir(&ruta)?;

        // Creamos la ruta para el archivo del dispositivo dentro
        // del directorio de datos de la app
        let ruta_dispositivo = directorio_datos.join("device_id.txt");
        let dispositivo = IdentificadorDispositivoArchivo::new(ruta_dispositivo)?;

        Ok(Self {
            almacen: Mutex::new(almacen),
            reloj: RelojSistema,
            generador_ids: GeneradorIdsUuid,
            dispositivo,
        })
    }

    #[cfg(test)]
    pub fn en_memoria() -> Self {
        let almacen = AlmacenEventosSqlite::en_memoria().unwrap();

        let id_unico = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let ruta_temp = std::env::temp_dir().join(format!("device_id_test_{}.txt", id_unico));
        let dispositivo = IdentificadorDispositivoArchivo::new(ruta_temp).unwrap();

        Self {
            almacen: Mutex::new(almacen),
            reloj: RelojSistema,
            generador_ids: GeneradorIdsUuid,
            dispositivo,
        }
    }
}

/// Piezas de la sesión con el servidor (Entrega 5). Van aparte de `Servicios`
/// porque los comandos de sesión son asíncronos y no usan el libro local:
/// nada personal depende de la sesión.
pub struct ServiciosSesion {
    /// La única puerta hacia el servidor.
    pub cliente: ClienteSocialHttp,
    /// El token vive en el almacén de secretos del sistema, no en un archivo.
    pub almacen: AlmacenSesionKeyring,
    pub reloj: RelojSistema,
}

impl ServiciosSesion {
    /// La dirección del servidor sale de `SERVER_URL` (por defecto
    /// `http://127.0.0.1:8000`).
    pub fn desde_entorno() -> Self {
        Self {
            cliente: ClienteSocialHttp::desde_entorno(),
            almacen: AlmacenSesionKeyring::nuevo(),
            reloj: RelojSistema,
        }
    }
}
