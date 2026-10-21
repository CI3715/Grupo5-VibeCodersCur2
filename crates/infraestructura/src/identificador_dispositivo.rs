use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;
use aplicacion::puertos::IdentificadorDispositivo;

pub struct IdentificadorDispositivoArchivo {
    id: String,
}

impl IdentificadorDispositivoArchivo {
    /// Inicializa el adaptador: si el archivo existe, lee el ID; si no, lo genera, lo guarda y lo retorna.
    pub fn new(ruta: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let id = if ruta.exists() {
            let contenido = fs::read_to_string(&ruta)?;
            let id_limpio = contenido.trim().to_string();
            if id_limpio.is_empty() {
                Self::crear_y_guardar(&ruta)?
            } else {
                id_limpio
            }
        } else {
            Self::crear_y_guardar(&ruta)?
        };

        Ok(Self { id })
    }

    fn crear_y_guardar(ruta: &Path) -> Result<String, Box<dyn std::error::Error>> {
        let nuevo_id = Uuid::new_v4().to_string();
        
        if let Some(parent) = ruta.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        
        fs::write(ruta, &nuevo_id)?;
        Ok(nuevo_id)
    }
}

impl IdentificadorDispositivo for IdentificadorDispositivoArchivo {
    fn obtener(&self) -> String {
        self.id.clone()
    }
}
