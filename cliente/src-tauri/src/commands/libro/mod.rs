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
//! La validación, el cifrado, el formato del archivo y la integración con
//! `SincronizarLibro` viven en `logica`, para poder probarlos sin el
//! runtime de Tauri.

mod logica;

pub use logica::{
    EVENTO_SINCRONIZACION_LIBRO, ErrorLibroDto, EstadoSincronizacionLibroDto, ExportarLibroDto,
    ImportarLibroDto, LONGITUD_MINIMA_FRASE, RechazadoDto, ServiciosLibro, SincronizarLibroDto,
    TipoErrorLibro, exportar, nucleo, sincronizar,
};
pub(crate) use logica::{configurar, error_del_libro, estado, texto_de_importacion};

use std::path::Path;

use aplicacion::puertos::IdentificadorDispositivo;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::composicion::Servicios;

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
