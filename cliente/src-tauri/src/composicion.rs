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
use crate::sugerencias::EstadoSugerencias;

/// Carpeta de datos de esta instancia, en vez del `app_data_dir` de Tauri.
pub const VARIABLE_DATOS: &str = "CUENTAS_CLARAS_DATOS";
/// Nombre legible del dispositivo (por ejemplo, `dispositivo-laptop`), en
/// vez del UUID que se genera la primera vez.
pub const VARIABLE_DISPOSITIVO: &str = "CUENTAS_CLARAS_DISPOSITIVO";

pub struct Servicios {
    /// SQLite no admite escrituras simultáneas desde varios hilos con la misma
    /// conexión; el `Mutex` hace que los comandos la usen de a uno.
    pub almacen: Mutex<AlmacenEventosSqlite>,
    pub reloj: RelojSistema,
    pub generador_ids: GeneradorIdsUuid,
    pub dispositivo: IdentificadorDispositivoArchivo,
    /// Índice de la sugerencia de categoría (Entrega 9). Si se necesitan los
    /// dos, se toma primero `almacen` y después este.
    pub sugerencias: Mutex<EstadoSugerencias>,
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
        if let Some(nombre) = nombre_de_dispositivo_del_entorno()? {
            // Se guarda en el archivo: la instancia sigue siendo el mismo
            // dispositivo aunque después se abra sin la variable.
            std::fs::create_dir_all(directorio_datos)?;
            std::fs::write(&ruta_dispositivo, &nombre)?;
        }
        let dispositivo = IdentificadorDispositivoArchivo::new(ruta_dispositivo)?;

        Ok(Self {
            almacen: Mutex::new(almacen),
            reloj: RelojSistema,
            generador_ids: GeneradorIdsUuid,
            dispositivo,
            sugerencias: Mutex::default(),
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
            sugerencias: Mutex::default(),
        }
    }
}

/// Lee [`VARIABLE_DISPOSITIVO`]. El nombre se usa como carpeta del
/// dispositivo en el destino de sincronización, así que solo acepta letras,
/// números, `-`, `_` y `.`.
fn nombre_de_dispositivo_del_entorno() -> Result<Option<String>, Box<dyn std::error::Error>> {
    let Some(nombre) = std::env::var_os(VARIABLE_DISPOSITIVO) else {
        return Ok(None);
    };
    let nombre = nombre.to_string_lossy().trim().to_string();
    if nombre.is_empty() {
        return Ok(None);
    }
    if !nombre_de_dispositivo_valido(&nombre) {
        return Err(format!(
            "{VARIABLE_DISPOSITIVO} solo admite letras, números, '-', '_' y '.': {nombre:?}"
        )
        .into());
    }
    Ok(Some(nombre))
}

fn nombre_de_dispositivo_valido(nombre: &str) -> bool {
    nombre != "."
        && nombre != ".."
        && nombre
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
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
    /// La dirección del servidor sale de `servidor_url::url_servidor`.
    ///
    /// Con [`VARIABLE_DISPOSITIVO`] cada instancia guarda su sesión aparte:
    /// dos instancias en la misma máquina (como en la demo de la Entrega 8)
    /// comparten el almacén de secretos del sistema, y sin esto la última en
    /// iniciar sesión le pisaría el token a la otra. Sin la variable, la
    /// entrada es la de siempre.
    pub fn desde_entorno() -> Self {
        let almacen = match nombre_de_dispositivo_del_entorno() {
            Ok(Some(dispositivo)) => AlmacenSesionKeyring::para_dispositivo(&dispositivo),
            _ => AlmacenSesionKeyring::nuevo(),
        };
        Self {
            cliente: ClienteSocialHttp::desde_entorno(),
            almacen,
            reloj: RelojSistema,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::nombre_de_dispositivo_valido;

    #[test]
    fn el_nombre_de_dispositivo_sirve_como_carpeta() {
        for nombre in ["dispositivo-laptop", "telefono_2", "pc.casa"] {
            assert!(nombre_de_dispositivo_valido(nombre), "{nombre}");
        }
        for nombre in ["..", "a/b", r"a\b", "con espacio", "ñandú"] {
            assert!(!nombre_de_dispositivo_valido(nombre), "{nombre}");
        }
    }
}
