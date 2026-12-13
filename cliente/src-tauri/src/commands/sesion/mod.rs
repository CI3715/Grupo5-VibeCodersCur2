//! Comandos Tauri de la sesión (Entrega 5): `registrar_usuario`,
//! `iniciar_sesion`, `cerrar_sesion` y `estado_sesion`.
//!
//! Son asíncronos para no bloquear la ventana mientras se espera al servidor.
//! Los errores llegan a la interfaz como `{ campo?, mensaje }` o como
//! `{ sin_conexion: true }`, sin trazas técnicas.
//!
//! La validación y las llamadas a los casos de uso viven en `logica`, para
//! poder probarlas sin el runtime de Tauri.

mod logica;

pub use logica::{ErrorSesionDto, EstadoSesionDto, InicioSesionDto, UsuarioDto};

use aplicacion::puertos::SolicitudRegistroUsuario;
use tauri::State;

use crate::composicion::ServiciosSesion;

#[tauri::command(rename_all = "snake_case")]
pub async fn registrar_usuario(
    sesion: State<'_, ServiciosSesion>,
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    contrasena: String,
) -> Result<UsuarioDto, ErrorSesionDto> {
    logica::registrar_con(
        &sesion.cliente,
        SolicitudRegistroUsuario {
            nombre_usuario,
            nombre_visible,
            correo,
            contrasena,
        },
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn iniciar_sesion(
    sesion: State<'_, ServiciosSesion>,
    correo: String,
    contrasena: String,
) -> Result<InicioSesionDto, ErrorSesionDto> {
    logica::iniciar_con(&sesion.cliente, &sesion.almacen, &correo, &contrasena).await
}

#[tauri::command]
pub async fn cerrar_sesion(sesion: State<'_, ServiciosSesion>) -> Result<(), ErrorSesionDto> {
    logica::cerrar_con(&sesion.almacen)
}

/// Se llama al abrir la app: dice si hay una sesión recordada, si venció o si
/// no hay ninguna.
#[tauri::command]
pub async fn estado_sesion(
    sesion: State<'_, ServiciosSesion>,
) -> Result<EstadoSesionDto, ErrorSesionDto> {
    Ok(logica::estado_con(&sesion.cliente, &sesion.almacen, &sesion.reloj).await)
}
