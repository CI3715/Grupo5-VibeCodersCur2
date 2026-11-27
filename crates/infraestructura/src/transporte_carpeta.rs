use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aplicacion::puertos::{
    ErrorTransporteSincronizacion, LoteSincronizacion, TransporteSincronizacion,
};

/// Transporte del libro mediante una carpeta compartida.
///
/// Cada dispositivo escribe exclusivamente dentro de su propia subcarpeta:
///
/// ```text
/// destino/
/// ├── laptop/
/// │   └── lote-001.lote
/// └── telefono/
///     └── lote-002.lote
/// ```
///
/// Los lotes son inmutables. Para evitar que otro dispositivo observe un
/// archivo parcialmente escrito, primero se escribe un temporal y después
/// se renombra al nombre definitivo.
#[derive(Debug, Clone)]
pub struct TransporteCarpeta {
    destino: PathBuf,
    dispositivo_actual: String,
}

impl TransporteCarpeta {
    pub fn nuevo(destino: impl Into<PathBuf>, dispositivo_actual: impl Into<String>) -> Self {
        Self {
            destino: destino.into(),
            dispositivo_actual: dispositivo_actual.into(),
        }
    }

    /// Comprueba que el destino raíz existe y es una carpeta.
    fn verificar_destino(&self) -> Result<(), ErrorTransporteSincronizacion> {
        let metadata = fs::metadata(&self.destino)
            .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

        if !metadata.is_dir() {
            return Err(ErrorTransporteSincronizacion::DestinoInaccesible);
        }

        Ok(())
    }

    /// Evita que un id o nombre de dispositivo pueda escapar de la carpeta
    /// configurada mediante componentes como `../`.
    fn nombre_seguro(valor: &str) -> bool {
        !valor.is_empty()
            && valor != "."
            && valor != ".."
            && !valor.contains('/')
            && !valor.contains('\\')
    }

    fn carpeta_dispositivo(&self) -> PathBuf {
        self.destino.join(&self.dispositivo_actual)
    }

    fn ruta_lote(carpeta: &Path, lote_id: &str) -> PathBuf {
        carpeta.join(format!("{lote_id}.lote"))
    }

    fn ruta_temporal(
        carpeta: &Path,
        lote_id: &str,
    ) -> Result<PathBuf, ErrorTransporteSincronizacion> {
        let ahora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ErrorTransporteSincronizacion::Interno)?
            .as_nanos();

        Ok(carpeta.join(format!(".{lote_id}.{}.{}.tmp", std::process::id(), ahora)))
    }

    fn escribir_temporal(
        ruta: &Path,
        contenido: &[u8],
    ) -> Result<(), ErrorTransporteSincronizacion> {
        let mut archivo = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(ruta)
            .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

        archivo
            .write_all(contenido)
            .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

        archivo
            .sync_all()
            .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

        Ok(())
    }
}

impl TransporteSincronizacion for TransporteCarpeta {
    fn traer(
        &mut self,
        lotes_ya_leidos: &[String],
    ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteSincronizacion> {
        self.verificar_destino()?;

        let entradas = fs::read_dir(&self.destino)
            .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

        let mut lotes = Vec::new();

        for entrada in entradas {
            let entrada = entrada.map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

            let tipo = entrada
                .file_type()
                .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

            if !tipo.is_dir() {
                continue;
            }

            let dispositivo = entrada.file_name().to_string_lossy().into_owned();

            // Un dispositivo nunca trae sus propios lotes.
            if dispositivo == self.dispositivo_actual {
                continue;
            }

            let archivos = fs::read_dir(entrada.path())
                .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

            for archivo in archivos {
                let archivo =
                    archivo.map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

                let tipo = archivo
                    .file_type()
                    .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

                if !tipo.is_file() {
                    continue;
                }

                let nombre = archivo.file_name().to_string_lossy().into_owned();

                // Los temporales nunca son visibles para otros dispositivos.
                let Some(lote_id) = nombre.strip_suffix(".lote") else {
                    continue;
                };

                if lotes_ya_leidos.iter().any(|id| id == lote_id) {
                    continue;
                }

                let contenido = fs::read(archivo.path())
                    .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

                lotes.push(LoteSincronizacion {
                    id: lote_id.to_string(),
                    dispositivo_origen: dispositivo.clone(),
                    contenido,
                });
            }
        }

        // No dependemos del orden que entregue el sistema de archivos.
        lotes.sort_by(|a, b| a.id.cmp(&b.id));

        Ok(lotes)
    }

    fn enviar(&mut self, lote: &LoteSincronizacion) -> Result<(), ErrorTransporteSincronizacion> {
        self.verificar_destino()?;

        if lote.dispositivo_origen != self.dispositivo_actual {
            return Err(ErrorTransporteSincronizacion::Interno);
        }

        if !Self::nombre_seguro(&self.dispositivo_actual) || !Self::nombre_seguro(&lote.id) {
            return Err(ErrorTransporteSincronizacion::Interno);
        }

        let carpeta = self.carpeta_dispositivo();

        fs::create_dir_all(&carpeta)
            .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

        let definitiva = Self::ruta_lote(&carpeta, &lote.id);

        // Reintentar exactamente el mismo lote es idempotente.
        if definitiva.exists() {
            let contenido_existente = fs::read(&definitiva)
                .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

            if contenido_existente == lote.contenido {
                return Ok(());
            }

            // Un lote ya publicado nunca puede cambiar.
            return Err(ErrorTransporteSincronizacion::Interno);
        }

        let temporal = Self::ruta_temporal(&carpeta, &lote.id)?;

        if let Err(error) = Self::escribir_temporal(&temporal, &lote.contenido) {
            let _ = fs::remove_file(&temporal);
            return Err(error);
        }

        if let Err(_error) = fs::rename(&temporal, &definitiva) {
            // Puede existir porque otro intento concurrente terminó primero.
            if definitiva.exists() {
                let existente = fs::read(&definitiva)
                    .map_err(|_| ErrorTransporteSincronizacion::DestinoInaccesible)?;

                let _ = fs::remove_file(&temporal);

                if existente == lote.contenido {
                    return Ok(());
                }

                return Err(ErrorTransporteSincronizacion::Interno);
            }

            let _ = fs::remove_file(&temporal);

            return Err(ErrorTransporteSincronizacion::DestinoInaccesible);
        }

        Ok(())
    }

    fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion> {
        // A diferencia de Git, una carpeta compartida no necesita commit
        // ni push. Enviar el archivo ya lo deja publicado.
        self.verificar_destino()
    }
}
