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

use aplicacion::casos_uso::{
    ErrorSincronizarLibro, ResultadoSincronizacionLibro, SincronizarLibro,
};
use aplicacion::puertos::{
    AlmacenEventos, AlmacenSincronizacionLibro, CifradorLibro, DatosEvento, DestinoLibro,
    ErrorCifradoLibro, ErrorFormatoLibro, ErrorTransporteSincronizacion, EventoLibro,
    EventoRechazado, FormatoLibro, GeneradorIds, IdentificadorDispositivo, InformeImportacion,
    Reloj, TipoDestinoLibro, TransporteSincronizacion,
};

use chrono::{DateTime, NaiveDate, Utc};
use cifrado::{ErrorCifrado, ParametrosKdf};
use dominio::cambio::MonedaCreada;
use dominio::libro::{
    CategoriaArchivada, CategoriaCreada, CategoriaEliminada, CategoriaRenombrada, CuentaCreada,
    GastoDeGrupoAplicado, MonedaBaseCambiada, MovimientoCorregido, MovimientoRegistrado,
    PresupuestoDefinido, PresupuestoQuitado, TasaEliminada, TasaRegistrada,
};
use infraestructura::sqlite_eventos::AlmacenEventosSqlite;
use infraestructura::transporte_carpeta::TransporteCarpeta;
use infraestructura::transporte_git::{CredencialesGit, ErrorTransporteGit, TransporteGit};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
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

impl From<ResultadoSincronizacionLibro> for SincronizarLibroDto {
    fn from(resultado: ResultadoSincronizacionLibro) -> Self {
        Self {
            enviados: resultado.enviados,
            recibidos: resultado.recibidos,
            rechazados: resultado.rechazados.into_iter().map(Into::into).collect(),
            ultima_sincronizacion: Some(resultado.ultima_sincronizacion),
        }
    }
}

fn error_del_libro(error: impl std::fmt::Debug) -> ErrorLibroDto {
    log::error!("Libro local: {error:?}");
    destino_inaccesible("No se pudo leer el libro de este dispositivo. Intenta de nuevo.")
}

fn error_sincronizar_libro(error: ErrorSincronizarLibro) -> ErrorLibroDto {
    match error {
        ErrorSincronizarLibro::Cifrado(ErrorCifradoLibro::FraseIncorrectaOContenidoDanado) => {
            frase_incorrecta(MENSAJE_FRASE)
        }

        ErrorSincronizarLibro::Cifrado(ErrorCifradoLibro::VersionNoSoportada)
        | ErrorSincronizarLibro::Formato(ErrorFormatoLibro::VersionNoSoportada) => {
            ErrorLibroDto::nuevo(
                TipoErrorLibro::VersionNoSoportada,
                "La versión del contenido recibido no está soportada.",
            )
        }

        ErrorSincronizarLibro::Cifrado(ErrorCifradoLibro::ArchivoInvalido)
        | ErrorSincronizarLibro::Formato(ErrorFormatoLibro::ArchivoInvalido) => {
            archivo_invalido("Uno de los lotes recibidos no tiene un formato válido.")
        }

        ErrorSincronizarLibro::Transporte(
            ErrorTransporteSincronizacion::CredencialesRechazadas,
        ) => credenciales_rechazadas(MENSAJE_CREDENCIALES),

        ErrorSincronizarLibro::Transporte(
            ErrorTransporteSincronizacion::DestinoInaccesible
            | ErrorTransporteSincronizacion::RemotoCambio
            | ErrorTransporteSincronizacion::Interno,
        ) => destino_inaccesible(MENSAJE_DESTINO),

        ErrorSincronizarLibro::Cifrado(ErrorCifradoLibro::Interno)
        | ErrorSincronizarLibro::Formato(ErrorFormatoLibro::Interno)
        | ErrorSincronizarLibro::Almacen
        | ErrorSincronizarLibro::Interno => {
            archivo_invalido("No se pudo completar la sincronización del libro.")
        }
    }
}

// --- Punto de integración con el núcleo -------------------------------------

/// Núcleo de respaldo e integración de sincronización de la Entrega 8.
/// Los comandos exteriores gestionan archivos, cifrado, secretos,
/// transporte y errores; esta sección opera sobre el libro y el formato.
///
/// - `sincronizar`: `SincronizarLibro` de Daniela sobre el puerto
///   `TransporteSincronizacion`, con el adaptador de Git de este archivo
///   (`TransporteGit`) o el de carpeta.
// pub: el generador de datos de demo (Entrega 10, ver
// herramientas::generar_demo) reusa importar_texto() para verificar, con
// una importación real, que lo que exportó se puede reimportar.
pub mod nucleo {
    use super::*;

    const FORMATO_LIBRO: &str = "cuentas-claras-libro";
    const VERSION_FORMATO: u32 = 1;

    pub struct FormatoLibroJsonl;

    pub struct CifradorLibroReal<'a> {
        parametros: &'a ParametrosKdf,
    }

    impl<'a> CifradorLibroReal<'a> {
        pub fn nuevo(parametros: &'a ParametrosKdf) -> Self {
            Self { parametros }
        }
    }

    impl CifradorLibro for CifradorLibroReal<'_> {
        fn cifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifradoLibro> {
            cifrado::cifrar(contenido, frase, self.parametros).map_err(error_cifrado_aplicacion)
        }

        fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifradoLibro> {
            cifrado::descifrar(contenido, frase).map_err(error_cifrado_aplicacion)
        }
    }

    fn error_cifrado_aplicacion(error: ErrorCifrado) -> ErrorCifradoLibro {
        match error {
            ErrorCifrado::FraseMuyCorta { .. } | ErrorCifrado::FraseIncorrectaOArchivoDanado => {
                ErrorCifradoLibro::FraseIncorrectaOContenidoDanado
            }

            ErrorCifrado::VersionNoSoportada { .. } => ErrorCifradoLibro::VersionNoSoportada,

            ErrorCifrado::ArchivoInvalido => ErrorCifradoLibro::ArchivoInvalido,
        }
    }

    #[derive(Debug, Serialize)]
    #[serde(deny_unknown_fields)]
    struct EncabezadoExportacion {
        formato: &'static str,
        version: u32,
        exportado_en: String,
        eventos: u32,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct EncabezadoImportacion {
        formato: String,
        version: u32,
        exportado_en: String,
        eventos: u32,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RegistroExportacion {
        id: String,
        tipo: String,
        registrado_en: String,
        dispositivo: String,
        datos: Value,
    }

    /// Texto en claro de la exportación y cantidad de eventos.
    pub fn texto_de_exportacion(
        almacen: &AlmacenEventosSqlite,
    ) -> Result<(String, u32), ErrorLibroDto> {
        let eventos = AlmacenEventos::listar(almacen).map_err(error_del_libro)?;
        let exportado_en = Utc::now().to_rfc3339();

        let contenido = serializar_eventos(&eventos, &exportado_en)?;
        let cantidad = u32::try_from(eventos.len()).map_err(|_| {
            archivo_invalido("El libro contiene demasiados eventos para exportarse.")
        })?;

        let texto = String::from_utf8(contenido)
            .map_err(|_| archivo_invalido("No se pudo preparar el archivo de respaldo."))?;

        Ok((texto, cantidad))
    }

    fn serializar_eventos(
        eventos: &[EventoLibro],
        exportado_en: &str,
    ) -> Result<Vec<u8>, ErrorLibroDto> {
        let cantidad = u32::try_from(eventos.len()).map_err(|_| {
            archivo_invalido("El libro contiene demasiados eventos para exportarse.")
        })?;

        let encabezado = EncabezadoExportacion {
            formato: FORMATO_LIBRO,
            version: VERSION_FORMATO,
            exportado_en: exportado_en.to_string(),
            eventos: cantidad,
        };

        let mut lineas = Vec::with_capacity(eventos.len() + 1);

        lineas.push(serde_json::to_string(&encabezado).map_err(|error| {
            log::error!("No se pudo serializar el encabezado del libro: {error}");
            archivo_invalido("No se pudo preparar el archivo de respaldo.")
        })?);

        for evento in eventos.iter().cloned() {
            let registro = registro_de_evento(evento)?;

            lineas.push(serde_json::to_string(&registro).map_err(|error| {
                log::error!("No se pudo serializar un evento del libro: {error}");
                archivo_invalido("No se pudo preparar el archivo de respaldo.")
            })?);
        }

        Ok(format!("{}\n", lineas.join("\n")).into_bytes())
    }

    /// Valida el texto completo y lo fusiona en una sola transacción.
    pub fn importar_texto(
        almacen: &mut AlmacenEventosSqlite,
        texto: &str,
    ) -> Result<InformeImportacion, ErrorLibroDto> {
        let eventos = parsear_exportacion(texto)?;
        AlmacenEventos::importar_eventos(almacen, eventos).map_err(error_del_libro)
    }

    fn registro_de_evento(evento: EventoLibro) -> Result<RegistroExportacion, ErrorLibroDto> {
        let (tipo, datos) = match evento.datos {
            DatosEvento::CuentaCreada(datos) => (CuentaCreada::TIPO, a_valor(&datos)?),
            DatosEvento::CategoriaCreada(datos) => (CategoriaCreada::TIPO, a_valor(&datos)?),
            DatosEvento::CategoriaRenombrada(datos) => {
                (CategoriaRenombrada::TIPO, a_valor(&datos)?)
            }

            DatosEvento::CategoriaArchivada(datos) => (CategoriaArchivada::TIPO, a_valor(&datos)?),

            DatosEvento::CategoriaEliminada(datos) => (CategoriaEliminada::TIPO, a_valor(&datos)?),

            DatosEvento::PresupuestoDefinido(datos) => {
                (PresupuestoDefinido::TIPO, a_valor(&datos)?)
            }

            DatosEvento::PresupuestoQuitado(datos) => (PresupuestoQuitado::TIPO, a_valor(&datos)?),

            DatosEvento::MovimientoRegistrado(datos) => {
                (MovimientoRegistrado::TIPO, a_valor(&datos)?)
            }
            DatosEvento::MovimientoCorregido(datos) => {
                (MovimientoCorregido::TIPO, a_valor(&datos)?)
            }
            DatosEvento::TasaRegistrada(datos) => (TasaRegistrada::TIPO, a_valor(&datos)?),
            DatosEvento::TasaEliminada(datos) => (TasaEliminada::TIPO, a_valor(&datos)?),
            DatosEvento::MonedaBaseCambiada(datos) => (MonedaBaseCambiada::TIPO, a_valor(&datos)?),
            DatosEvento::MonedaCreada(datos) => (MonedaCreada::TIPO, a_valor(&datos)?),
            DatosEvento::GastoDeGrupoAplicado(datos) => {
                (GastoDeGrupoAplicado::TIPO, a_valor(&datos)?)
            }
        };
        Ok(RegistroExportacion {
            id: evento.id,
            tipo: tipo.to_string(),
            registrado_en: evento.momento,
            dispositivo: evento.dispositivo_origen,
            datos,
        })
    }

    fn a_valor<T: Serialize>(datos: &T) -> Result<Value, ErrorLibroDto> {
        serde_json::to_value(datos).map_err(|error| {
            log::error!("No se pudo serializar un evento del libro: {error}");
            archivo_invalido("No se pudo preparar el archivo de respaldo.")
        })
    }

    fn parsear_exportacion(texto: &str) -> Result<Vec<EventoLibro>, ErrorLibroDto> {
        let mut lineas = texto.split_terminator('\n');
        let primera = lineas.next().ok_or_else(|| {
            archivo_invalido("El archivo de respaldo está vacío o no tiene encabezado.")
        })?;
        let encabezado: EncabezadoImportacion =
            serde_json::from_str(primera.trim_end_matches('\r')).map_err(|_| {
                archivo_invalido("El encabezado del archivo de respaldo no es válido.")
            })?;

        if encabezado.formato != FORMATO_LIBRO {
            return Err(archivo_invalido(
                "El archivo no es una copia de Cuentas Claras.",
            ));
        }
        if encabezado.version != VERSION_FORMATO {
            return Err(ErrorLibroDto::nuevo(
                TipoErrorLibro::VersionNoSoportada,
                format!(
                    "El archivo usa la versión {} del formato y la aplicación soporta la versión {}.",
                    encabezado.version, VERSION_FORMATO
                ),
            ));
        }
        if DateTime::parse_from_rfc3339(&encabezado.exportado_en).is_err() {
            return Err(archivo_invalido(
                "La fecha de exportación del encabezado no es válida.",
            ));
        }

        let mut eventos = Vec::new();
        let mut ids = std::collections::HashSet::new();
        for (indice, linea) in lineas.enumerate() {
            let numero_linea = indice + 2;
            if linea.trim().is_empty() {
                return Err(archivo_invalido(format!(
                    "La línea {numero_linea} está vacía; el archivo está mal formado."
                )));
            }
            let registro: RegistroExportacion = serde_json::from_str(linea.trim_end_matches('\r'))
                .map_err(|_| {
                    archivo_invalido(format!(
                        "El evento de la línea {numero_linea} no tiene un formato válido."
                    ))
                })?;
            if registro.id.trim().is_empty() || registro.dispositivo.trim().is_empty() {
                return Err(archivo_invalido(format!(
                    "El evento de la línea {numero_linea} no tiene id o dispositivo de origen."
                )));
            }
            if DateTime::parse_from_rfc3339(&registro.registrado_en).is_err() {
                return Err(archivo_invalido(format!(
                    "El momento de registro del evento de la línea {numero_linea} no es válido."
                )));
            }
            if !ids.insert(registro.id.clone()) {
                return Err(archivo_invalido(format!(
                    "El identificador {} aparece más de una vez en el archivo.",
                    registro.id
                )));
            }
            eventos.push(evento_desde_registro(registro, numero_linea)?);
        }
        if eventos.len() != encabezado.eventos as usize {
            return Err(archivo_invalido(format!(
                "El encabezado indica {} eventos, pero el archivo contiene {}.",
                encabezado.eventos,
                eventos.len()
            )));
        }
        Ok(eventos)
    }

    impl FormatoLibro for FormatoLibroJsonl {
        fn serializar(
            &self,
            eventos: &[EventoLibro],
            exportado_en: &str,
        ) -> Result<Vec<u8>, ErrorFormatoLibro> {
            serializar_eventos(eventos, exportado_en).map_err(error_formato)
        }

        fn deserializar(&self, contenido: &[u8]) -> Result<Vec<EventoLibro>, ErrorFormatoLibro> {
            let texto =
                std::str::from_utf8(contenido).map_err(|_| ErrorFormatoLibro::ArchivoInvalido)?;

            parsear_exportacion(texto).map_err(error_formato)
        }
    }

    fn error_formato(error: ErrorLibroDto) -> ErrorFormatoLibro {
        match error.tipo {
            TipoErrorLibro::VersionNoSoportada => ErrorFormatoLibro::VersionNoSoportada,

            TipoErrorLibro::ArchivoInvalido => ErrorFormatoLibro::ArchivoInvalido,

            _ => ErrorFormatoLibro::Interno,
        }
    }

    fn evento_desde_registro(
        registro: RegistroExportacion,
        numero_linea: usize,
    ) -> Result<EventoLibro, ErrorLibroDto> {
        let datos = match registro.tipo.as_str() {
            CuentaCreada::TIPO => DatosEvento::CuentaCreada(desde_valor(registro.datos)?),
            CategoriaCreada::TIPO => DatosEvento::CategoriaCreada(desde_valor(registro.datos)?),
            CategoriaRenombrada::TIPO => {
                DatosEvento::CategoriaRenombrada(desde_valor(registro.datos)?)
            }

            CategoriaArchivada::TIPO => {
                DatosEvento::CategoriaArchivada(desde_valor(registro.datos)?)
            }

            CategoriaEliminada::TIPO => {
                DatosEvento::CategoriaEliminada(desde_valor(registro.datos)?)
            }

            PresupuestoDefinido::TIPO => {
                DatosEvento::PresupuestoDefinido(desde_valor(registro.datos)?)
            }

            PresupuestoQuitado::TIPO => {
                DatosEvento::PresupuestoQuitado(desde_valor(registro.datos)?)
            }

            MovimientoRegistrado::TIPO => {
                DatosEvento::MovimientoRegistrado(desde_valor(registro.datos)?)
            }
            MovimientoCorregido::TIPO => {
                DatosEvento::MovimientoCorregido(desde_valor(registro.datos)?)
            }
            TasaRegistrada::TIPO => DatosEvento::TasaRegistrada(desde_valor(registro.datos)?),
            TasaEliminada::TIPO => DatosEvento::TasaEliminada(desde_valor(registro.datos)?),
            MonedaBaseCambiada::TIPO => {
                DatosEvento::MonedaBaseCambiada(desde_valor(registro.datos)?)
            }
            MonedaCreada::TIPO => DatosEvento::MonedaCreada(desde_valor(registro.datos)?),
            GastoDeGrupoAplicado::TIPO => {
                DatosEvento::GastoDeGrupoAplicado(desde_valor(registro.datos)?)
            }
            _ => {
                return Err(archivo_invalido(format!(
                    "El evento de la línea {numero_linea} tiene un tipo desconocido."
                )));
            }
        };
        validar_datos_evento(&datos, numero_linea)?;
        Ok(EventoLibro {
            id: registro.id,
            momento: registro.registrado_en,
            dispositivo_origen: registro.dispositivo,
            datos,
        })
    }

    fn desde_valor<T: DeserializeOwned>(valor: Value) -> Result<T, ErrorLibroDto> {
        serde_json::from_value(valor)
            .map_err(|_| archivo_invalido("Los datos de un evento no coinciden con su tipo."))
    }

    fn validar_datos_evento(datos: &DatosEvento, linea: usize) -> Result<(), ErrorLibroDto> {
        let no_vacio = |valor: &str| !valor.trim().is_empty();
        let decimal_valido = |valor: &str| decimal_texto_valido(valor, true, None);
        let fecha_valida = |valor: &str| NaiveDate::parse_from_str(valor, "%Y-%m-%d").is_ok();
        let mes_valido = |mes: &str| {
            mes.len() == 7
                && mes.as_bytes()[4] == b'-'
                && NaiveDate::parse_from_str(&format!("{mes}-01"), "%Y-%m-%d").is_ok()
        };
        let valido = match datos {
            DatosEvento::CuentaCreada(d) => {
                no_vacio(&d.cuenta_id)
                    && no_vacio(&d.nombre)
                    && no_vacio(&d.moneda)
                    && decimal_valido(&d.saldo_inicial)
            }
            DatosEvento::CategoriaCreada(d) => no_vacio(&d.categoria_id) && no_vacio(&d.nombre),
            DatosEvento::CategoriaRenombrada(d) => no_vacio(&d.categoria_id) && no_vacio(&d.nombre),

            DatosEvento::CategoriaArchivada(d) => no_vacio(&d.categoria_id),

            DatosEvento::CategoriaEliminada(d) => no_vacio(&d.categoria_id),

            DatosEvento::PresupuestoDefinido(d) => {
                no_vacio(&d.categoria_id)
                    && no_vacio(&d.moneda)
                    && decimal_texto_valido(&d.limite, false, None)
                    && d.limite
                        .parse::<rust_decimal::Decimal>()
                        .is_ok_and(|valor| valor > rust_decimal::Decimal::ZERO)
                    && decimal_texto_valido(&d.umbral, false, None)
                    && d.umbral
                        .parse::<rust_decimal::Decimal>()
                        .is_ok_and(|valor| {
                            valor > rust_decimal::Decimal::ZERO
                                && valor < rust_decimal::Decimal::ONE
                        })
                    && mes_valido(&d.desde_mes)
            }

            DatosEvento::PresupuestoQuitado(d) => {
                no_vacio(&d.categoria_id) && d.desde_mes.as_deref().is_none_or(mes_valido)
            }

            DatosEvento::MovimientoRegistrado(d) => {
                no_vacio(&d.movimiento_id)
                    && no_vacio(&d.cuenta_id)
                    && no_vacio(&d.categoria_id)
                    && decimal_texto_valido(&d.monto, false, None)
                    && d.monto
                        .parse::<rust_decimal::Decimal>()
                        .is_ok_and(|m| m > 0.into())
                    && fecha_valida(&d.fecha)
            }
            DatosEvento::MovimientoCorregido(d) => {
                no_vacio(&d.ajuste_id)
                    && no_vacio(&d.cuenta_id)
                    && no_vacio(&d.movimiento_id)
                    && decimal_texto_valido(&d.monto_correcto, false, None)
                    && d.monto_correcto
                        .parse::<rust_decimal::Decimal>()
                        .is_ok_and(|monto| monto >= 0.into())
                    && decimal_valido(&d.diferencia)
                    && fecha_valida(&d.fecha)
            }
            DatosEvento::TasaRegistrada(d) => {
                no_vacio(&d.tasa_id)
                    && no_vacio(&d.origen)
                    && no_vacio(&d.destino)
                    && d.origen != d.destino
                    && no_vacio(&d.fuente)
                    && decimal_texto_valido(&d.valor, false, Some(8))
                    && d.valor
                        .parse::<rust_decimal::Decimal>()
                        .is_ok_and(|valor| valor > 0.into())
                    && fecha_valida(&d.fecha)
            }
            DatosEvento::TasaEliminada(d) => no_vacio(&d.tasa_id),
            DatosEvento::MonedaBaseCambiada(d) => no_vacio(&d.codigo),
            DatosEvento::MonedaCreada(d) => {
                no_vacio(&d.codigo)
                    && no_vacio(&d.nombre)
                    && no_vacio(&d.simbolo)
                    && d.decimales <= dominio::cambio::MAXIMO_DECIMALES
                    && d.codigo.len() >= 3
                    && d.codigo.len() <= 5
                    && d.codigo
                        .chars()
                        .all(|caracter| caracter.is_ascii_uppercase())
            }
            DatosEvento::GastoDeGrupoAplicado(d) => {
                no_vacio(&d.origen_id)
                    && no_vacio(&d.cuenta_id)
                    && no_vacio(&d.grupo_id)
                    && no_vacio(&d.categoria_id)
                    && no_vacio(&d.grupo_nombre)
                    && no_vacio(&d.gasto_id)
                    && no_vacio(&d.concepto)
                    && decimal_texto_valido(&d.monto, false, None)
                    && d.monto
                        .parse::<rust_decimal::Decimal>()
                        .is_ok_and(|monto| monto > 0.into())
                    && fecha_valida(&d.fecha)
            }
        };
        if valido {
            Ok(())
        } else {
            Err(archivo_invalido(format!(
                "Los datos del evento de la línea {linea} no son válidos."
            )))
        }
    }

    fn decimal_texto_valido(
        texto: &str,
        permitir_negativo: bool,
        max_decimales: Option<usize>,
    ) -> bool {
        let texto = texto.trim();
        let unsigned = if permitir_negativo {
            texto.strip_prefix('-').unwrap_or(texto)
        } else {
            texto
        };
        let (entera, fraccion) = match unsigned.split_once('.') {
            Some((entera, fraccion)) if !fraccion.is_empty() => (entera, Some(fraccion)),
            Some(_) => return false,
            None => (unsigned, None),
        };
        if entera.is_empty() || !entera.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        if let Some(fraccion) = fraccion
            && (!fraccion.bytes().all(|byte| byte.is_ascii_digit())
                || max_decimales.is_some_and(|maximo| fraccion.len() > maximo))
        {
            return false;
        }
        texto.parse::<rust_decimal::Decimal>().is_ok()
    }

    pub enum Transporte {
        Git(TransporteGit),
        Carpeta(TransporteCarpeta),
    }

    impl TransporteSincronizacion for Transporte {
        fn traer(
            &mut self,
            lotes_ya_leidos: &[String],
        ) -> Result<Vec<aplicacion::puertos::LoteSincronizacion>, ErrorTransporteSincronizacion>
        {
            match self {
                Transporte::Git(transporte) => {
                    TransporteSincronizacion::traer(transporte, lotes_ya_leidos)
                }
                Transporte::Carpeta(transporte) => {
                    TransporteSincronizacion::traer(transporte, lotes_ya_leidos)
                }
            }
        }

        fn enviar(
            &mut self,
            lote: &aplicacion::puertos::LoteSincronizacion,
        ) -> Result<(), ErrorTransporteSincronizacion> {
            match self {
                Transporte::Git(transporte) => TransporteSincronizacion::enviar(transporte, lote),
                Transporte::Carpeta(transporte) => {
                    TransporteSincronizacion::enviar(transporte, lote)
                }
            }
        }

        fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion> {
            match self {
                Transporte::Git(transporte) => TransporteSincronizacion::publicar(transporte),
                Transporte::Carpeta(transporte) => TransporteSincronizacion::publicar(transporte),
            }
        }
    }

    pub fn sincronizar<R, G>(
        almacen: &Mutex<AlmacenEventosSqlite>,
        mut transporte: Transporte,
        frase: &str,
        parametros_kdf: &ParametrosKdf,
        reloj: &R,
        generador_ids: &G,
        dispositivo: &str,
    ) -> Result<SincronizarLibroDto, ErrorLibroDto>
    where
        R: Reloj,
        G: GeneradorIds,
    {
        let cifrador = CifradorLibroReal::nuevo(parametros_kdf);
        let formato = FormatoLibroJsonl;

        let mut almacen = almacen.lock().map_err(error_del_libro)?;

        let resultado = SincronizarLibro::nuevo(
            &mut *almacen,
            &mut transporte,
            &cifrador,
            &formato,
            reloj,
            generador_ids,
            dispositivo,
            frase,
        )
        .ejecutar()
        .map_err(error_sincronizar_libro)?;

        Ok(resultado.into())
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
    if let Ok(valor) = serde_json::from_slice::<serde_json::Value>(primera)
        && (valor.get("formato").and_then(|formato| formato.as_str()) == Some(FORMATO_CIFRADO)
            || (valor.get("kdf").is_some() && valor.get("nonce").is_some()))
    {
        return true;
    }
    primera
        .windows(b"nonce".len())
        .any(|ventana| ventana == b"nonce")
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
        match cifrado::descifrar(&contenido, frase) {
            Ok(claro) => claro,
            Err(ErrorCifrado::ArchivoInvalido | ErrorCifrado::FraseIncorrectaOArchivoDanado) => {
                return Err(frase_incorrecta(MENSAJE_FRASE));
            }
            Err(error) => return Err(error.into()),
        }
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

pub fn sincronizar<R, G>(
    almacen: &Mutex<AlmacenEventosSqlite>,
    libro: &ServiciosLibro,
    dispositivo: &str,
    reloj: &R,
    generador_ids: &G,
) -> Result<SincronizarLibroDto, ErrorLibroDto>
where
    R: Reloj,
    G: GeneradorIds,
{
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
        TipoDestinoLibro::Carpeta => {
            nucleo::Transporte::Carpeta(TransporteCarpeta::nuevo(destino.destino, dispositivo))
        }
    };
    nucleo::sincronizar(
        almacen,
        transporte,
        &frase,
        &libro.parametros_kdf,
        reloj,
        generador_ids,
        dispositivo,
    )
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
    sincronizar(
        &servicios.almacen,
        &libro,
        &servicios.dispositivo.obtener(),
        &servicios.reloj,
        &servicios.generador_ids,
    )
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
        let aviso = match sincronizar(
            &servicios.almacen,
            &libro,
            &servicios.dispositivo.obtener(),
            &servicios.reloj,
            &servicios.generador_ids,
        ) {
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
    use aplicacion::puertos::AlmacenEventos;
    use dominio::libro::{TipoCuenta, TipoMovimiento};
    use tempfile::TempDir;

    const FRASE: &str = "una frase de paso larga";

    fn almacen() -> Mutex<AlmacenEventosSqlite> {
        Mutex::new(AlmacenEventosSqlite::en_memoria().unwrap())
    }

    fn baratos() -> ParametrosKdf {
        ParametrosKdf::nuevos(8, 1, 1).unwrap()
    }

    fn evento_cuenta(id: &str, cuenta_id: &str, saldo: &str) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-11-20T09:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-prueba".to_string(),
            datos: DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: cuenta_id.to_string(),
                nombre: "Efectivo".to_string(),
                tipo: TipoCuenta::Efectivo,
                moneda: "USD".to_string(),
                saldo_inicial: saldo.to_string(),
            }),
        }
    }

    fn libro_con_todos_los_eventos() -> AlmacenEventosSqlite {
        let mut almacen = AlmacenEventosSqlite::en_memoria().unwrap();
        let eventos = [
            evento_cuenta("ev-1", "c-1", "100.00"),
            EventoLibro {
                id: "ev-2".into(),
                momento: "2026-11-20T09:01:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::CategoriaCreada(CategoriaCreada {
                    categoria_id: "cat-1".into(),
                    nombre: "Comida".into(),
                    tipo: TipoMovimiento::Gasto,
                    padre_id: None,
                }),
            },
            EventoLibro {
                id: "ev-3".into(),
                momento: "2026-11-20T09:02:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "mov-1".into(),
                    cuenta_id: "c-1".into(),
                    tipo: TipoMovimiento::Gasto,
                    monto: "10.00".into(),
                    fecha: "2026-11-20".into(),
                    categoria_id: "cat-1".into(),
                    nota: Some("Almuerzo".into()),
                }),
            },
            EventoLibro {
                id: "ev-4".into(),
                momento: "2026-11-20T09:03:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::MovimientoCorregido(MovimientoCorregido {
                    ajuste_id: "aj-1".into(),
                    cuenta_id: "c-1".into(),
                    movimiento_id: "mov-1".into(),
                    monto_correcto: "8.00".into(),
                    diferencia: "2.00".into(),
                    fecha: "2026-11-20".into(),
                }),
            },
            EventoLibro {
                id: "ev-5".into(),
                momento: "2026-11-20T09:04:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "t-1".into(),
                    origen: "USD".into(),
                    destino: "VES".into(),
                    valor: "36.50".into(),
                    fecha: "2026-11-20".into(),
                    fuente: "BCV".into(),
                }),
            },
            EventoLibro {
                id: "ev-6".into(),
                momento: "2026-11-20T09:05:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::TasaEliminada(TasaEliminada {
                    tasa_id: "t-1".into(),
                }),
            },
            EventoLibro {
                id: "ev-7".into(),
                momento: "2026-11-20T09:06:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                    codigo: "USD".into(),
                }),
            },
            EventoLibro {
                id: "ev-8".into(),
                momento: "2026-11-20T09:07:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::MonedaCreada(MonedaCreada {
                    codigo: "ORO".into(),
                    nombre: "Gramos de oro".into(),
                    simbolo: "g".into(),
                    decimales: 3,
                }),
            },
            EventoLibro {
                id: "ev-9".into(),
                momento: "2026-11-20T09:08:00Z".into(),
                dispositivo_origen: "servidor".into(),
                datos: DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                    origen_id: "cambio-1".into(),
                    cuenta_id: "c-1".into(),
                    grupo_id: "g-1".into(),
                    categoria_id: "cat-otros-gastos".into(),
                    grupo_nombre: "Viaje".into(),
                    gasto_id: "gasto-1".into(),
                    concepto: "Cena".into(),
                    monto: "5.00".into(),
                    fecha: "2026-11-20".into(),
                    con_residuo: false,
                }),
            },
        ];
        for evento in eventos {
            AlmacenEventos::guardar(&mut almacen, evento).unwrap();
        }
        almacen
    }

    fn tipo(r: Result<impl std::fmt::Debug, ErrorLibroDto>) -> TipoErrorLibro {
        r.unwrap_err().tipo
    }

    #[test]
    fn exportar_libro_incluye_todos_los_eventos_y_no_modifica_el_libro() {
        let almacen = libro_con_todos_los_eventos();
        let antes = AlmacenEventos::listar(&almacen).unwrap();

        let (texto, cantidad) = nucleo::texto_de_exportacion(&almacen).unwrap();
        let despues = AlmacenEventos::listar(&almacen).unwrap();
        let lineas: Vec<&str> = texto.lines().collect();
        let encabezado: serde_json::Value = serde_json::from_str(lineas[0]).unwrap();

        assert_eq!(cantidad, 9);
        assert_eq!(encabezado["formato"], "cuentas-claras-libro");
        assert_eq!(encabezado["version"], 1);
        assert_eq!(encabezado["eventos"], 9);
        assert_eq!(lineas.len(), 10);
        assert_eq!(antes, despues);
        assert!(!texto.contains("token"));
        assert!(!texto.contains("frase"));
    }

    #[test]
    fn importar_y_reimportar_el_archivo_es_idempotente() {
        let fuente = libro_con_todos_los_eventos();
        let (texto, _) = nucleo::texto_de_exportacion(&fuente).unwrap();
        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();

        let primero = nucleo::importar_texto(&mut destino, &texto).unwrap();
        let segundo = nucleo::importar_texto(&mut destino, &texto).unwrap();

        assert_eq!(primero.nuevos, 9);
        assert_eq!(primero.existentes, 0);
        assert!(primero.rechazados.is_empty());
        assert_eq!(segundo.nuevos, 0);
        assert_eq!(segundo.existentes, 9);
        assert!(segundo.rechazados.is_empty());
        assert_eq!(
            AlmacenEventos::listar(&destino).unwrap(),
            AlmacenEventos::listar(&fuente).unwrap()
        );
    }

    #[test]
    fn importar_archivo_parcial_no_elimina_eventos_locales() {
        let fuente = libro_con_todos_los_eventos();
        let (texto, _) = nucleo::texto_de_exportacion(&fuente).unwrap();
        let lineas: Vec<&str> = texto.lines().collect();
        let mut encabezado: serde_json::Value = serde_json::from_str(lineas[0]).unwrap();
        encabezado["eventos"] = serde_json::json!(1);
        let parcial = format!("{}\n{}\n", encabezado, lineas[2]);

        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();
        AlmacenEventos::guardar(&mut destino, evento_cuenta("local", "c-local", "50.00")).unwrap();
        let informe = nucleo::importar_texto(&mut destino, &parcial).unwrap();

        let eventos = AlmacenEventos::listar(&destino).unwrap();
        assert_eq!(informe.nuevos, 1);
        assert!(eventos.iter().any(|evento| evento.id == "local"));
        assert!(eventos.iter().any(|evento| evento.id == "ev-2"));
        assert_eq!(eventos.len(), 2);
    }

    #[test]
    fn archivo_invalido_se_rechaza_completo_antes_de_importar() {
        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();
        let texto = concat!(
            "{\"formato\":\"cuentas-claras-libro\",\"version\":1,",
            "\"exportado_en\":\"2026-11-26T12:00:00Z\",\"eventos\":2}\n",
            "{\"id\":\"ev-1\",\"tipo\":\"CuentaCreada\",",
            "\"registrado_en\":\"2026-11-20T09:00:00Z\",",
            "\"dispositivo\":\"laptop\",\"datos\":{\"cuenta_id\":\"c-1\",",
            "\"nombre\":\"Efectivo\",\"tipo\":\"efectivo\",",
            "\"moneda\":\"USD\",\"saldo_inicial\":\"100.00\"}}\n",
            "{\"id\":\"ev-2\",\"tipo\":\"TipoDesconocido\",",
            "\"registrado_en\":\"2026-11-20T09:01:00Z\",",
            "\"dispositivo\":\"laptop\",\"datos\":{}}\n"
        );

        assert_eq!(
            tipo(nucleo::importar_texto(&mut destino, texto)),
            TipoErrorLibro::ArchivoInvalido
        );
        assert!(AlmacenEventos::listar(&destino).unwrap().is_empty());
    }

    #[test]
    fn importar_rechaza_id_conflictivo_y_aplica_el_resto() {
        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();
        AlmacenEventos::guardar(&mut destino, evento_cuenta("ev-1", "c-local", "100.00")).unwrap();
        let fuente = libro_con_todos_los_eventos();
        let (texto, _) = nucleo::texto_de_exportacion(&fuente).unwrap();

        let informe = nucleo::importar_texto(&mut destino, &texto).unwrap();

        assert_eq!(informe.rechazados.len(), 1);
        assert_eq!(informe.rechazados[0].id, "ev-1");
        assert_eq!(informe.nuevos, 8);
        assert_eq!(AlmacenEventos::listar(&destino).unwrap().len(), 9);
        assert_eq!(
            AlmacenEventos::listar(&destino).unwrap()[0],
            evento_cuenta("ev-1", "c-local", "100.00")
        );
    }

    #[test]
    fn importar_identifica_una_version_de_formato_no_soportada() {
        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();
        let texto = "{\"formato\":\"cuentas-claras-libro\",\"version\":2,\
            \"exportado_en\":\"2026-11-26T12:00:00Z\",\"eventos\":0}\n";
        let error = nucleo::importar_texto(&mut destino, texto).unwrap_err();
        assert_eq!(error.tipo, TipoErrorLibro::VersionNoSoportada);
        assert!(error.mensaje.contains('2') && error.mensaje.contains('1'));
        assert!(AlmacenEventos::listar(&destino).unwrap().is_empty());
    }

    #[test]
    fn importar_rechaza_un_conteo_que_no_coincide_con_el_archivo() {
        let fuente = libro_con_todos_los_eventos();
        let (texto, _) = nucleo::texto_de_exportacion(&fuente).unwrap();
        let lineas: Vec<&str> = texto.lines().collect();
        let mut encabezado: serde_json::Value = serde_json::from_str(lineas[0]).unwrap();
        encabezado["eventos"] = serde_json::json!(10);
        let texto = format!(
            "{}\n{}\n",
            encabezado,
            lineas
                .iter()
                .skip(1)
                .copied()
                .collect::<Vec<_>>()
                .join("\n")
        );
        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();

        assert_eq!(
            tipo(nucleo::importar_texto(&mut destino, &texto)),
            TipoErrorLibro::ArchivoInvalido
        );
        assert!(AlmacenEventos::listar(&destino).unwrap().is_empty());
    }

    #[test]
    fn exportar_sin_cifrar_escribe_jsonl_legible_sin_frase() {
        let fuente = libro_con_todos_los_eventos();
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("libro.jsonl");

        let resultado = exportar(&fuente, &ruta, false, None, &baratos()).unwrap();

        let texto = fs::read_to_string(ruta).unwrap();
        let encabezado: serde_json::Value =
            serde_json::from_str(texto.lines().next().unwrap()).unwrap();
        assert_eq!(resultado.eventos, 9);
        assert_eq!(encabezado["eventos"], 9);
        assert!(texto.lines().count() > 1);
        assert!(!texto.contains(FRASE));
    }

    #[test]
    fn exportacion_cifrada_se_importa_con_parametros_kdf_baratos_en_pruebas() {
        let fuente = libro_con_todos_los_eventos();
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("libro.ccl");
        exportar(&fuente, &ruta, true, Some(FRASE), &baratos()).unwrap();

        let texto = texto_de_importacion(&ruta, Some(FRASE)).unwrap();
        let mut destino = AlmacenEventosSqlite::en_memoria().unwrap();
        let informe = nucleo::importar_texto(&mut destino, &texto).unwrap();

        assert_eq!(informe.nuevos, 9);
        assert_eq!(
            AlmacenEventos::listar(&destino).unwrap(),
            AlmacenEventos::listar(&fuente).unwrap()
        );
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
    fn importar_un_archivo_con_cabecera_cifrada_alterada_muestra_error_de_dano() {
        let tmp = TempDir::new().unwrap();
        let ruta = tmp.path().join("respaldo.cc");
        let archivo = cifrado::cifrar(b"contenido", FRASE, &baratos()).unwrap();
        let archivo = String::from_utf8(archivo).unwrap();
        let (cabecera, cuerpo) = archivo.split_once('\n').unwrap();
        let cabecera = cabecera.replace(FORMATO_CIFRADO, "formato-alterado");
        fs::write(&ruta, format!("{cabecera}\n{cuerpo}")).unwrap();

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
        let error = sincronizar(
            &almacen(),
            &servicios,
            "laptop",
            &infraestructura::RelojSistema,
            &infraestructura::GeneradorIdsUuid,
        )
        .unwrap_err();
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

#[cfg(test)]
#[path = "libro_dos_dispositivos.rs"]
mod dos_dispositivos;
