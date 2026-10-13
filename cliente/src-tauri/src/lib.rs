mod commands;

/// Punto de entrada de la aplicación Tauri: configura y abre la ventana
/// principal definida en `tauri.conf.json`.
///
/// Los comandos que la interfaz llama con `invoke('nombre')` se registran
/// aquí con `.invoke_handler(tauri::generate_handler![nombre])`.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // TEMPORAL: estado en memoria de las cuentas hasta tener los casos de uso.
        .manage(commands::cuentas::AlmacenTemporal::default())
        .invoke_handler(tauri::generate_handler![
            commands::ping::ping_servidor,
            commands::cuentas::listar_monedas,
            commands::cuentas::listar_cuentas,
            commands::cuentas::crear_cuenta,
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
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicación Tauri");
}
