//! Comandos Tauri del respaldo y la sincronización del libro (Entrega 8).
//! Llevan `_libro` en el nombre para no chocar con `sincronizar()` de la
//! Entrega 7, que es la sincronización con el servidor.
//!
//! - `exportar_libro({ ruta, cifrar, frase? })` → `{ eventos }`
//! - `importar_libro({ ruta, frase? })` → `{ nuevos, existentes, rechazados }`
//! - `configurar_sincronizacion({ tipo, destino, credenciales?, frase })`
//! - `sincronizar_libro()` → `{ enviados, recibidos, rechazados, ultima_sincronizacion }`
//! - `estado_sincronizacion_libro()` → `{ configurada, tipo, destino, ultima_sincronizacion }`
//!
//! Si algo falla, la promesa se rechaza con
//! `{ tipo, mensaje, detalle? }`, donde `tipo` es uno de los cinco del
//! contrato: `frase_incorrecta`, `version_no_soportada`, `archivo_invalido`,
//! `destino_inaccesible` o `credenciales_rechazadas`. `mensaje` ya está
//! listo para mostrarse y nunca lleva trazas técnicas (RNF-18).
//!
//! El servidor de Cuentas Claras no participa: nada de esto hace peticiones
//! HTTP a él (RNF-01, INV-16).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aplicacion::puertos::{
    AlmacenSincronizacionLibro, DestinoLibro, EventoRechazado, IdentificadorDispositivo,
    InformeImportacion, TipoDestinoLibro,
};
use cifrado::{ErrorCifrado, ParametrosKdf};
use infraestructura::sqlite_eventos::AlmacenEventosSqlite;
use infraestructura::transporte_git::{CredencialesGit, ErrorTransporteGit, TransporteGit};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::adaptadores::{
    ErrorAlmacenKeyring, SecretosSincronizacion, SecretosSincronizacionKeyring,
};
use crate::composicion::Servicios;

/// Mínimo de caracteres de la frase de paso (sección 2.3).
pub const LONGITUD_MINIMA_FRASE: usize = 12;
/// Evento que la app emite a la interfaz después de la sincronización
/// automática al abrir. La carga es `{ ok }` o `{ error }`.
pub const EVENTO_SINCRONIZACION_LIBRO: &str = "sincronizacion_libro";
/// Usuario que se manda con un token solo (sin `usuario:`). GitHub acepta
/// cualquiera cuando la contraseña es un token personal.
const USUARIO_TOKEN: &str = "x-access-token";
/// Primera línea de un archivo cifrado con el crate `cifrado`.
const FORMATO_CIFRADO: &str = "cuentas-claras-cifrado";

// --- Estado de la app --------------------------------------------------------

/// Piezas de la sincronización del libro que no viven en `Servicios`.
pub struct ServiciosLibro {
    /// Carpeta de datos de esta instancia: ahí vive la copia local del
    /// repositorio Git.
    pub directorio_datos: PathBuf,
    pub secretos: Box<dyn SecretosSincronizacion + Send + Sync>,
    /// Costo de Argon2id. Los de producción en la app; baratos en pruebas.
    pub parametros_kdf: ParametrosKdf,
}

impl ServiciosLibro {
    pub fn nuevo(directorio_datos: &Path, dispositivo: &str) -> Self {
        Self {
            directorio_datos: directorio_datos.to_path_buf(),
            secretos: Box::new(SecretosSincronizacionKeyring::para_dispositivo(dispositivo)),
            parametros_kdf: ParametrosKdf::RECOMENDADOS,
        }
    }

    fn copia_git(&self) -> PathBuf {
        self.directorio_datos
            .join("sincronizacion-libro")
            .join("git")
    }
}

// --- DTOs --------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ExportarLibroDto {
    pub eventos: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RechazadoDto {
    pub id: String,
    pub motivo: String,
}

impl From<EventoRechazado> for RechazadoDto {
    fn from(r: EventoRechazado) -> Self {
        Self {
            id: r.id,
            motivo: r.motivo,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ImportarLibroDto {
    pub nuevos: u32,
    pub existentes: u32,
    pub rechazados: Vec<RechazadoDto>,
}

impl From<InformeImportacion> for ImportarLibroDto {
    fn from(informe: InformeImportacion) -> Self {
        Self {
            nuevos: informe.nuevos,
            existentes: informe.existentes,
            rechazados: informe.rechazados.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SincronizarLibroDto {
    pub enviados: u32,
    pub recibidos: u32,
    pub rechazados: Vec<RechazadoDto>,
    pub ultima_sincronizacion: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EstadoSincronizacionLibroDto {
    pub configurada: bool,
    /// `"git"`, `"carpeta"` o `null`.
    pub tipo: Option<&'static str>,
    pub destino: Option<String>,
    pub ultima_sincronizacion: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoErrorLibro {
    FraseIncorrecta,
    VersionNoSoportada,
    ArchivoInvalido,
    DestinoInaccesible,
    CredencialesRechazadas,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ErrorLibroDto {
    pub tipo: TipoErrorLibro,
    pub mensaje: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detalle: Option<String>,
}

impl ErrorLibroDto {
    fn nuevo(tipo: TipoErrorLibro, mensaje: impl Into<String>) -> Self {
        Self {
            tipo,
            mensaje: mensaje.into(),
            detalle: None,
        }
    }

    fn con_detalle(mut self, detalle: impl Into<String>) -> Self {
        self.detalle = Some(detalle.into());
        self
    }
}

// --- Mensajes del contrato (sección 2.7) -----------------------------------

const MENSAJE_FRASE: &str = "Frase de paso incorrecta o archivo dañado.";
const MENSAJE_DESTINO: &str =
    "No se pudo llegar al repositorio o a la carpeta. Se reintentará; no se perdió nada.";
const MENSAJE_CREDENCIALES: &str = "El repositorio rechazó las credenciales. Actualízalas en \
     Sincronización con tu usuario y un token con permiso de escritura.";

fn frase_incorrecta(mensaje: impl Into<String>) -> ErrorLibroDto {
    ErrorLibroDto::nuevo(TipoErrorLibro::FraseIncorrecta, mensaje)
}

fn archivo_invalido(mensaje: impl Into<String>) -> ErrorLibroDto {
    ErrorLibroDto::nuevo(TipoErrorLibro::ArchivoInvalido, mensaje)
}

fn destino_inaccesible(mensaje: impl Into<String>) -> ErrorLibroDto {
    ErrorLibroDto::nuevo(TipoErrorLibro::DestinoInaccesible, mensaje)
}

fn credenciales_rechazadas(mensaje: impl Into<String>) -> ErrorLibroDto {
    ErrorLibroDto::nuevo(TipoErrorLibro::CredencialesRechazadas, mensaje)
}

impl From<ErrorCifrado> for ErrorLibroDto {
    fn from(error: ErrorCifrado) -> Self {
        match error {
            ErrorCifrado::FraseMuyCorta { minimo } => frase_incorrecta(format!(
                "La frase de paso debe tener al menos {minimo} caracteres."
            )),
            ErrorCifrado::FraseIncorrectaOArchivoDanado => frase_incorrecta(MENSAJE_FRASE),
            ErrorCifrado::VersionNoSoportada { .. } => {
                // El mensaje del crate ya dice qué versión tiene el archivo y
                // cuál soporta la app.
                ErrorLibroDto::nuevo(TipoErrorLibro::VersionNoSoportada, error.to_string())
            }
            ErrorCifrado::ArchivoInvalido => archivo_invalido(error.to_string()),
        }
    }
}

impl From<ErrorTransporteGit> for ErrorLibroDto {
    fn from(error: ErrorTransporteGit) -> Self {
        log::warn!("Sincronización del libro por Git: {error}");
        match error {
            ErrorTransporteGit::CredencialesRechazadas(detalle) => {
                credenciales_rechazadas(MENSAJE_CREDENCIALES).con_detalle(detalle)
            }
            ErrorTransporteGit::DestinoInaccesible(detalle) => {
                destino_inaccesible(MENSAJE_DESTINO).con_detalle(detalle)
            }
            ErrorTransporteGit::RemotoCambio => destino_inaccesible(MENSAJE_DESTINO),
            ErrorTransporteGit::LoteDistinto(_) | ErrorTransporteGit::Local(_) => {
                destino_inaccesible(
                    "La copia local del repositorio tiene un problema. Se reintentará; no se perdió nada.",
                )
            }
        }
    }
}

impl From<ErrorAlmacenKeyring> for ErrorLibroDto {
    fn from(error: ErrorAlmacenKeyring) -> Self {
        log::warn!("Almacén de secretos: {error:?}");
        credenciales_rechazadas(
            "No se pudo usar el almacén de secretos del sistema para la frase y las credenciales.",
        )
    }
}

fn error_del_libro(error: impl std::fmt::Debug) -> ErrorLibroDto {
    log::error!("Libro local: {error:?}");
    destino_inaccesible("No se pudo leer el libro de este dispositivo. Intenta de nuevo.")
}

// --- Punto de integración con el núcleo -------------------------------------

/// Lo que falta de otros integrantes de la Entrega 8. Los comandos ya hacen
/// todo lo demás (archivos, cifrado, secretos, transporte y errores) y solo
/// pasan por aquí para lo que es del núcleo.
///
/// - `texto_de_exportacion` e `importar_texto`: `ExportarLibro` e
///   `ImportarLibro` de Jose, con el formato de `docs/formato-exportacion.md`.
/// - `sincronizar`: `SincronizarLibro` de Daniela sobre el puerto
///   `TransporteSincronizacion`, con el adaptador de Git de este archivo
///   (`TransporteGit`) o el de carpeta.
mod nucleo {
    use super::*;

    fn sin_conectar(que: &str, de: &str) -> ErrorLibroDto {
        log::warn!("{que} todavía no está conectado (falta {de}).");
        archivo_invalido(format!("{que} todavía no está disponible en esta versión."))
    }

    /// Texto en claro de la exportación y cantidad de eventos.
    pub fn texto_de_exportacion(
        _almacen: &AlmacenEventosSqlite,
    ) -> Result<(String, u32), ErrorLibroDto> {
        Err(sin_conectar("Exportar copia de seguridad", "ExportarLibro"))
    }

    /// Valida el texto completo y lo fusiona en una sola transacción.
    pub fn importar_texto(
        _almacen: &mut AlmacenEventosSqlite,
        _texto: &str,
    ) -> Result<InformeImportacion, ErrorLibroDto> {
        Err(sin_conectar("Importar copia de seguridad", "ImportarLibro"))
    }

    // Los campos se leen al conectar `SincronizarLibro`.
    #[allow(dead_code)]
    pub enum Transporte {
        Git(TransporteGit),
        Carpeta(PathBuf),
    }

    pub fn sincronizar(
        _almacen: &Mutex<AlmacenEventosSqlite>,
        _transporte: Transporte,
        _frase: &str,
    ) -> Result<SincronizarLibroDto, ErrorLibroDto> {
        Err(destino_inaccesible(
            "La sincronización del libro todavía no está disponible en esta versión.",
        ))
    }
}

// --- Lógica de los comandos (sin Tauri, para poder probarla) ---------------

fn validar_frase(frase: Option<&str>) -> Result<&str, ErrorLibroDto> {
    match frase {
        Some(f) if f.chars().count() >= LONGITUD_MINIMA_FRASE => Ok(f),
        _ => Err(frase_incorrecta(format!(
            "La frase de paso debe tener al menos {LONGITUD_MINIMA_FRASE} caracteres."
        ))),
    }
}

/// Escribe a un nombre temporal y renombra: si algo falla a mitad, no queda
/// un respaldo incompleto con el nombre final.
fn escribir_archivo(ruta: &Path, contenido: &[u8]) -> Result<(), ErrorLibroDto> {
    let no_se_pudo = |e: std::io::Error| {
        log::warn!("No se pudo escribir {}: {e}", ruta.display());
        destino_inaccesible("No se pudo escribir el archivo en esa ruta.")
    };
    if ruta.as_os_str().is_empty() || ruta.is_dir() {
        return Err(destino_inaccesible(
            "Indica el nombre del archivo de respaldo.",
        ));
    }
    let mut temporal = ruta.as_os_str().to_owned();
    temporal.push(".tmp");
    let temporal = PathBuf::from(temporal);
    fs::write(&temporal, contenido).map_err(no_se_pudo)?;
    fs::rename(&temporal, ruta).map_err(|e| {
        let _ = fs::remove_file(&temporal);
        no_se_pudo(e)
    })
}

/// La primera línea de un archivo cifrado es la cabecera JSON del crate
/// `cifrado`.
fn esta_cifrado(contenido: &[u8]) -> bool {
    let primera = contenido.split(|b| *b == b'\n').next().unwrap_or_default();
    serde_json::from_slice::<serde_json::Value>(primera)
        .ok()
        .and_then(|v| {
            v.get("formato")
                .and_then(|f| f.as_str())
                .map(str::to_string)
        })
        .as_deref()
        == Some(FORMATO_CIFRADO)
}

pub fn exportar(
    almacen: &AlmacenEventosSqlite,
    ruta: &Path,
    cifrar: bool,
    frase: Option<&str>,
    parametros: &ParametrosKdf,
) -> Result<ExportarLibroDto, ErrorLibroDto> {
    let frase = if cifrar {
        Some(validar_frase(frase)?)
    } else {
        None
    };
    let (texto, eventos) = nucleo::texto_de_exportacion(almacen)?;
    let contenido = match frase {
        Some(frase) => cifrado::cifrar(texto.as_bytes(), frase, parametros)?,
        None => texto.into_bytes(),
    };
    escribir_archivo(ruta, &contenido)?;
    Ok(ExportarLibroDto { eventos })
}

/// Descifra y deja el texto listo antes de tocar el libro: con una frase
/// incorrecta o un archivo dañado, el libro no cambia.
fn texto_de_importacion(ruta: &Path, frase: Option<&str>) -> Result<String, ErrorLibroDto> {
    let contenido = fs::read(ruta).map_err(|e| {
        log::warn!("No se pudo leer {}: {e}", ruta.display());
        archivo_invalido("No se pudo leer el archivo seleccionado.")
    })?;
    let claro = if esta_cifrado(&contenido) {
        let frase = frase.filter(|f| !f.is_empty()).ok_or_else(|| {
            frase_incorrecta("El archivo está cifrado: escribe su frase de paso.")
        })?;
        cifrado::descifrar(&contenido, frase)?
    } else {
        contenido
    };
    String::from_utf8(claro)
        .map_err(|_| archivo_invalido("El archivo no es una copia de Cuentas Claras."))
}

/// `"usuario:token"` o solo `"token"`. Vacío es "sin credenciales".
fn parsear_credenciales(texto: Option<&str>) -> Option<CredencialesGit> {
    let texto = texto.map(str::trim).filter(|t| !t.is_empty())?;
    let (usuario, token) = match texto.split_once(':') {
        Some((usuario, token)) if !usuario.is_empty() => (usuario, token),
        _ => (USUARIO_TOKEN, texto),
    };
    Some(CredencialesGit {
        usuario: usuario.to_string(),
        token: token.to_string(),
    })
}

/// `https://usuario:token@host/...`: el secreto terminaría guardado en la
/// configuración del destino, que no es secreta.
fn url_con_credenciales(url: &str) -> bool {
    let Some((_, resto)) = url.split_once("://") else {
        return false;
    };
    let autoridad = resto.split('/').next().unwrap_or_default();
    autoridad.contains('@')
}

pub fn configurar(
    almacen: &Mutex<AlmacenEventosSqlite>,
    secretos: &dyn SecretosSincronizacion,
    tipo: &str,
    destino: &str,
    credenciales: Option<&str>,
    frase: &str,
) -> Result<(), ErrorLibroDto> {
    let frase = validar_frase(Some(frase))?;
    let destino = destino.trim();
    if destino.is_empty() {
        return Err(destino_inaccesible(
            "Indica la dirección del repositorio o la carpeta compartida.",
        ));
    }

    let tipo = match tipo {
        "git" => TipoDestinoLibro::Git,
        "carpeta" => TipoDestinoLibro::Carpeta,
        _ => {
            return Err(destino_inaccesible(
                "Elige un destino: repositorio Git o carpeta compartida.",
            ));
        }
    };

    match tipo {
        TipoDestinoLibro::Git => {
            if url_con_credenciales(destino) {
                return Err(credenciales_rechazadas(
                    "No pongas el usuario ni el token dentro de la dirección: escríbelos en el campo de credenciales.",
                ));
            }
            // Sin credenciales nuevas se conservan las guardadas: la pantalla
            // no tiene por qué volver a pedir el token al cambiar la frase.
            if let Some(nuevas) = parsear_credenciales(credenciales) {
                secretos.guardar_credenciales_git(Some(&nuevas))?;
            }
        }
        TipoDestinoLibro::Carpeta => {
            if !Path::new(destino).is_dir() {
                return Err(destino_inaccesible(
                    "La carpeta no existe o no se puede abrir.",
                ));
            }
            secretos.guardar_credenciales_git(None)?;
        }
    }
    secretos.guardar_frase(frase)?;

    let mut libro = almacen.lock().map_err(error_del_libro)?;
    libro
        .configurar_destino(DestinoLibro {
            tipo,
            destino: destino.to_string(),
        })
        .map_err(error_del_libro)
}

pub fn estado(
    almacen: &Mutex<AlmacenEventosSqlite>,
) -> Result<EstadoSincronizacionLibroDto, ErrorLibroDto> {
    let libro = almacen.lock().map_err(error_del_libro)?;
    let destino = libro.destino().map_err(error_del_libro)?;
    let ultima_sincronizacion = libro.ultima_sincronizacion().map_err(error_del_libro)?;
    Ok(EstadoSincronizacionLibroDto {
        configurada: destino.is_some(),
        tipo: destino.as_ref().map(|d| match d.tipo {
            TipoDestinoLibro::Git => "git",
            TipoDestinoLibro::Carpeta => "carpeta",
        }),
        destino: destino.map(|d| d.destino),
        ultima_sincronizacion,
    })
}

pub fn sincronizar(
    almacen: &Mutex<AlmacenEventosSqlite>,
    libro: &ServiciosLibro,
    dispositivo: &str,
) -> Result<SincronizarLibroDto, ErrorLibroDto> {
    let destino = almacen
        .lock()
        .map_err(error_del_libro)?
        .destino()
        .map_err(error_del_libro)?
        .ok_or_else(|| destino_inaccesible("Configura un destino antes de sincronizar."))?;
    let frase = libro.secretos.leer_frase()?.ok_or_else(|| {
        frase_incorrecta("No hay frase de paso guardada: vuelve a configurar la sincronización.")
    })?;

    let transporte = match destino.tipo {
        TipoDestinoLibro::Git => nucleo::Transporte::Git(TransporteGit::nuevo(
            destino.destino,
            libro.copia_git(),
            dispositivo,
            libro.secretos.leer_credenciales_git()?,
        )?),
        TipoDestinoLibro::Carpeta => nucleo::Transporte::Carpeta(PathBuf::from(destino.destino)),
    };
    nucleo::sincronizar(almacen, transporte, &frase)
}

// --- Comandos Tauri ---------------------------------------------------------

// `async`: Argon2id, el disco y la red tardan, y un comando síncrono
// bloquearía la ventana mientras tanto.

#[tauri::command(async)]
pub fn exportar_libro(
    servicios: State<'_, Servicios>,
    libro: State<'_, ServiciosLibro>,
    ruta: String,
    cifrar: bool,
    frase: Option<String>,
) -> Result<ExportarLibroDto, ErrorLibroDto> {
    let almacen = servicios.almacen.lock().map_err(error_del_libro)?;
    exportar(
        &almacen,
        Path::new(&ruta),
        cifrar,
        frase.as_deref(),
        &libro.parametros_kdf,
    )
}

#[tauri::command(async)]
pub fn importar_libro(
    servicios: State<'_, Servicios>,
    ruta: String,
    frase: Option<String>,
) -> Result<ImportarLibroDto, ErrorLibroDto> {
    // Descifrar antes de bloquear el libro: Argon2id tarda y los demás
    // comandos pueden seguir usándolo mientras tanto.
    let texto = texto_de_importacion(Path::new(&ruta), frase.as_deref())?;
    let mut almacen = servicios.almacen.lock().map_err(error_del_libro)?;
    Ok(nucleo::importar_texto(&mut almacen, &texto)?.into())
}

#[tauri::command(async)]
pub fn configurar_sincronizacion(
    servicios: State<'_, Servicios>,
    libro: State<'_, ServiciosLibro>,
    tipo: String,
    destino: String,
    credenciales: Option<String>,
    frase: String,
) -> Result<(), ErrorLibroDto> {
    configurar(
        &servicios.almacen,
        libro.secretos.as_ref(),
        &tipo,
        &destino,
        credenciales.as_deref(),
        &frase,
    )
}

#[tauri::command(async)]
pub fn sincronizar_libro(
    servicios: State<'_, Servicios>,
    libro: State<'_, ServiciosLibro>,
) -> Result<SincronizarLibroDto, ErrorLibroDto> {
    sincronizar(&servicios.almacen, &libro, &servicios.dispositivo.obtener())
}

#[tauri::command]
pub fn estado_sincronizacion_libro(
    servicios: State<'_, Servicios>,
) -> Result<EstadoSincronizacionLibroDto, ErrorLibroDto> {
    estado(&servicios.almacen)
}

#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum AvisoSincronizacionLibro {
    Ok { ok: SincronizarLibroDto },
    Error { error: ErrorLibroDto },
}

/// Sincroniza el libro una vez al abrir la app, si hay un destino
/// configurado, y avisa a la interfaz con [`EVENTO_SINCRONIZACION_LIBRO`].
/// Corre en otro hilo: la ventana abre sin esperar a la red.
pub fn sincronizar_al_abrir<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let servicios = app.state::<Servicios>();
        let libro = app.state::<ServiciosLibro>();
        let configurada = estado(&servicios.almacen)
            .map(|e| e.configurada)
            .unwrap_or(false);
        if !configurada {
            return;
        }
        let aviso = match sincronizar(&servicios.almacen, &libro, &servicios.dispositivo.obtener())
        {
            Ok(ok) => AvisoSincronizacionLibro::Ok { ok },
            Err(error) => AvisoSincronizacionLibro::Error { error },
        };
        if let Err(e) = app.emit(EVENTO_SINCRONIZACION_LIBRO, aviso) {
            log::warn!("No se pudo avisar la sincronización del libro: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adaptadores::SecretosEnMemoria;
    use tempfile::TempDir;

    const FRASE: &str = "una frase de paso larga";

    fn almacen() -> Mutex<AlmacenEventosSqlite> {
        Mutex::new(AlmacenEventosSqlite::en_memoria().unwrap())
    }

    fn baratos() -> ParametrosKdf {
        ParametrosKdf::nuevos(8, 1, 1).unwrap()
    }

    fn tipo(r: Result<impl std::fmt::Debug, ErrorLibroDto>) -> TipoErrorLibro {
        r.unwrap_err().tipo
    }

    #[test]
    fn los_errores_se_serializan_con_el_contrato() {
        let json = serde_json::to_value(frase_incorrecta(MENSAJE_FRASE)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "tipo": "frase_incorrecta",
                "mensaje": "Frase de paso incorrecta o archivo dañado."
            })
        );
        let json =
            serde_json::to_value(destino_inaccesible(MENSAJE_DESTINO).con_detalle("sin red"))
                .unwrap();
        assert_eq!(json["tipo"], "destino_inaccesible");
        assert_eq!(json["detalle"], "sin red");

        for (t, esperado) in [
            (TipoErrorLibro::VersionNoSoportada, "version_no_soportada"),
            (TipoErrorLibro::ArchivoInvalido, "archivo_invalido"),
            (
                TipoErrorLibro::CredencialesRechazadas,
                "credenciales_rechazadas",
            ),
        ] {
            assert_eq!(serde_json::to_value(t).unwrap(), esperado);
        }
    }

    #[test]
    fn traduce_los_errores_del_cifrado() {
        assert_eq!(
            ErrorLibroDto::from(ErrorCifrado::FraseIncorrectaOArchivoDanado),
            frase_incorrecta(MENSAJE_FRASE)
        );
        let version = ErrorLibroDto::from(ErrorCifrado::VersionNoSoportada {
            encontrada: 9,
            soportada: 1,
        });
        assert_eq!(version.tipo, TipoErrorLibro::VersionNoSoportada);
        assert!(version.mensaje.contains('9') && version.mensaje.contains('1'));
        assert_eq!(
            ErrorLibroDto::from(ErrorCifrado::ArchivoInvalido).tipo,
            TipoErrorLibro::ArchivoInvalido
        );
    }

    #[test]
    fn traduce_los_errores_del_transporte_sin_trazas() {
        let error = ErrorLibroDto::from(ErrorTransporteGit::CredencialesRechazadas("401".into()));
        assert_eq!(error.tipo, TipoErrorLibro::CredencialesRechazadas);
        assert_eq!(error.mensaje, MENSAJE_CREDENCIALES);

        for e in [
            ErrorTransporteGit::DestinoInaccesible("sin red".into()),
            ErrorTransporteGit::RemotoCambio,
            ErrorTransporteGit::Local("disco lleno".into()),
        ] {
            let error = ErrorLibroDto::from(e);
            assert_eq!(error.tipo, TipoErrorLibro::DestinoInaccesible);
            assert!(!error.mensaje.contains('\n'));
        }
    }

    #[test]
    fn exportar_cifrado_pide_una_frase_de_doce_caracteres() {
        let libro = almacen();
        let libro = libro.lock().unwrap();
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("respaldo.cc");
        for frase in [None, Some(""), Some("corta")] {
            assert_eq!(
                tipo(exportar(&libro, &ruta, true, frase, &baratos())),
                TipoErrorLibro::FraseIncorrecta
            );
        }
        assert!(!ruta.exists());
    }

    #[test]
    fn importar_con_frase_incorrecta_no_llega_al_libro() {
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("respaldo.cc");
        let cifrado = cifrado::cifrar(
            b"{\"formato\":\"cuentas-claras-libro\"}\n",
            FRASE,
            &baratos(),
        )
        .unwrap();
        fs::write(&ruta, cifrado).unwrap();

        assert_eq!(
            texto_de_importacion(&ruta, Some("otra frase de paso larga")),
            Err(frase_incorrecta(MENSAJE_FRASE))
        );
        assert_eq!(
            tipo(texto_de_importacion(&ruta, None)),
            TipoErrorLibro::FraseIncorrecta
        );
        assert_eq!(
            texto_de_importacion(&ruta, Some(FRASE)).unwrap(),
            "{\"formato\":\"cuentas-claras-libro\"}\n"
        );
    }

    #[test]
    fn importar_un_archivo_alterado_es_frase_incorrecta_o_archivo_danado() {
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("respaldo.cc");
        let mut cifrado = cifrado::cifrar(b"contenido", FRASE, &baratos()).unwrap();
        let ultimo = cifrado.len() - 2;
        cifrado[ultimo] = if cifrado[ultimo] == b'A' { b'B' } else { b'A' };
        fs::write(&ruta, cifrado).unwrap();

        assert_eq!(
            texto_de_importacion(&ruta, Some(FRASE)),
            Err(frase_incorrecta(MENSAJE_FRASE))
        );
    }

    #[test]
    fn importar_sin_cifrar_no_pide_frase() {
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("respaldo.jsonl");
        fs::write(
            &ruta,
            "{\"formato\":\"cuentas-claras-libro\",\"version\":1}\n",
        )
        .unwrap();
        assert!(texto_de_importacion(&ruta, None).is_ok());
    }

    #[test]
    fn importar_un_archivo_que_no_existe_es_archivo_invalido() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(
            tipo(texto_de_importacion(&tmp.path().join("no-existe"), None)),
            TipoErrorLibro::ArchivoInvalido
        );
    }

    #[test]
    fn escribir_el_respaldo_no_deja_temporales() {
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("respaldo.cc");
        escribir_archivo(&ruta, b"datos").unwrap();
        assert_eq!(fs::read(&ruta).unwrap(), b"datos");
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
        assert_eq!(
            tipo(escribir_archivo(tmp.path(), b"x")),
            TipoErrorLibro::DestinoInaccesible
        );
    }

    #[test]
    fn configurar_git_guarda_los_secretos_fuera_del_libro() {
        let libro = almacen();
        let secretos = SecretosEnMemoria::default();

        configurar(
            &libro,
            &secretos,
            "git",
            " https://github.com/beto/libro.git ",
            Some("beto:ghp_secreto"),
            FRASE,
        )
        .unwrap();

        assert_eq!(secretos.leer_frase().unwrap().as_deref(), Some(FRASE));
        assert_eq!(
            secretos.leer_credenciales_git().unwrap(),
            Some(CredencialesGit {
                usuario: "beto".into(),
                token: "ghp_secreto".into()
            })
        );
        assert_eq!(
            estado(&libro).unwrap(),
            EstadoSincronizacionLibroDto {
                configurada: true,
                tipo: Some("git"),
                destino: Some("https://github.com/beto/libro.git".into()),
                ultima_sincronizacion: None,
            }
        );
    }

    #[test]
    fn reconfigurar_git_sin_credenciales_conserva_las_guardadas() {
        let libro = almacen();
        let secretos = SecretosEnMemoria::default();
        configurar(
            &libro,
            &secretos,
            "git",
            "https://x/r.git",
            Some("tok"),
            FRASE,
        )
        .unwrap();
        configurar(
            &libro,
            &secretos,
            "git",
            "https://x/r.git",
            Some("  "),
            FRASE,
        )
        .unwrap();

        assert_eq!(
            secretos.leer_credenciales_git().unwrap(),
            Some(CredencialesGit {
                usuario: USUARIO_TOKEN.into(),
                token: "tok".into()
            })
        );
    }

    #[test]
    fn configurar_rechaza_el_token_dentro_de_la_url() {
        let libro = almacen();
        let secretos = SecretosEnMemoria::default();
        assert_eq!(
            tipo(configurar(
                &libro,
                &secretos,
                "git",
                "https://beto:ghp_secreto@github.com/beto/libro.git",
                None,
                FRASE,
            )),
            TipoErrorLibro::CredencialesRechazadas
        );
        assert!(!estado(&libro).unwrap().configurada);
        // Una URL SSH con `@` en el usuario no es un secreto.
        assert!(!url_con_credenciales("git@github.com:beto/libro.git"));
    }

    #[test]
    fn configurar_carpeta_exige_que_exista_y_borra_las_credenciales() {
        let libro = almacen();
        let secretos = SecretosEnMemoria::default();
        let tmp = TempDir::new().unwrap();
        configurar(
            &libro,
            &secretos,
            "git",
            "https://x/r.git",
            Some("tok"),
            FRASE,
        )
        .unwrap();

        assert_eq!(
            tipo(configurar(
                &libro,
                &secretos,
                "carpeta",
                &tmp.path().join("no-existe").to_string_lossy(),
                None,
                FRASE,
            )),
            TipoErrorLibro::DestinoInaccesible
        );

        let carpeta = tmp.path().to_string_lossy().into_owned();
        configurar(&libro, &secretos, "carpeta", &carpeta, None, FRASE).unwrap();
        assert_eq!(secretos.leer_credenciales_git().unwrap(), None);
        assert_eq!(estado(&libro).unwrap().tipo, Some("carpeta"));
    }

    #[test]
    fn configurar_valida_frase_tipo_y_destino() {
        let libro = almacen();
        let secretos = SecretosEnMemoria::default();
        assert_eq!(
            tipo(configurar(
                &libro,
                &secretos,
                "git",
                "https://x/r.git",
                None,
                "corta"
            )),
            TipoErrorLibro::FraseIncorrecta
        );
        assert_eq!(
            tipo(configurar(
                &libro,
                &secretos,
                "ftp",
                "https://x/r.git",
                None,
                FRASE
            )),
            TipoErrorLibro::DestinoInaccesible
        );
        assert_eq!(
            tipo(configurar(&libro, &secretos, "git", "   ", None, FRASE)),
            TipoErrorLibro::DestinoInaccesible
        );
        assert_eq!(secretos.leer_frase().unwrap(), None);
    }

    #[test]
    fn estado_sin_configurar() {
        assert_eq!(
            estado(&almacen()).unwrap(),
            EstadoSincronizacionLibroDto {
                configurada: false,
                tipo: None,
                destino: None,
                ultima_sincronizacion: None,
            }
        );
    }

    #[test]
    fn sincronizar_sin_destino_lo_explica() {
        let tmp = TempDir::new().unwrap();
        let servicios = ServiciosLibro {
            directorio_datos: tmp.path().to_path_buf(),
            secretos: Box::new(SecretosEnMemoria::default()),
            parametros_kdf: baratos(),
        };
        let error = sincronizar(&almacen(), &servicios, "laptop").unwrap_err();
        assert_eq!(error.tipo, TipoErrorLibro::DestinoInaccesible);
        assert_eq!(error.mensaje, "Configura un destino antes de sincronizar.");
    }

    #[test]
    fn parsea_las_credenciales_de_la_pantalla() {
        assert_eq!(parsear_credenciales(None), None);
        assert_eq!(parsear_credenciales(Some("  ")), None);
        assert_eq!(
            parsear_credenciales(Some("beto:abc:def")),
            Some(CredencialesGit {
                usuario: "beto".into(),
                token: "abc:def".into()
            })
        );
        assert_eq!(
            parsear_credenciales(Some("ghp_solo")).unwrap().usuario,
            USUARIO_TOKEN
        );
    }
}
