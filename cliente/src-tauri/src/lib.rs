mod adaptadores;
mod commands;
mod composicion;

use tauri::Manager;

use composicion::{Servicios, ServiciosSesion};

/// Punto de entrada de la aplicación Tauri: configura y abre la ventana
/// principal definida en `tauri.conf.json`.
///
/// Los comandos que la interfaz llama con `invoke('nombre')` se registran
/// aquí con `.invoke_handler(tauri::generate_handler![nombre])`.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::ping::ping_servidor,
            commands::cuentas::listar_monedas,
            commands::cuentas::listar_cuentas,
            commands::cuentas::crear_cuenta,
            commands::movimientos::listar_categorias,
            commands::movimientos::crear_categoria,
            commands::movimientos::registrar_movimiento,
            commands::movimientos::corregir_movimiento,
            commands::movimientos::detalle_cuenta,
            commands::cambio::crear_moneda,
            commands::cambio::registrar_tasa,
            commands::cambio::eliminar_tasa,
            commands::cambio::listar_tasas,
            commands::cambio::obtener_moneda_base,
            commands::cambio::cambiar_moneda_base,
            commands::cambio::consultar_patrimonio,
            commands::sesion::registrar_usuario,
            commands::sesion::iniciar_sesion,
            commands::sesion::cerrar_sesion,
            commands::sesion::estado_sesion,
            commands::social::buscar_usuario,
            commands::social::invitar_amigo,
            commands::social::responder_amistad,
            commands::social::listar_amistades,
            commands::social::eliminar_amistad,
            commands::social::crear_grupo,
            commands::social::listar_grupos,
            commands::social::invitar_a_grupo,
            commands::social::responder_invitacion_grupo,
            commands::social::registrar_gasto_grupo,
            commands::social::ver_grupo,
            commands::social::previsualizar_division,
        ])
        .setup(|app| {
            // Logs en consola solo en desarrollo (`npm run tauri dev`).
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // La base de datos vive en la carpeta de datos de la app, que Tauri
            // resuelve según el sistema operativo y el `identifier` de
            // tauri.conf.json.
            let directorio_datos = app.path().app_data_dir()?;
            app.manage(Servicios::abrir(&directorio_datos)?);
            app.manage(ServiciosSesion::desde_entorno());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicación Tauri");
}
