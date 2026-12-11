mod adaptadores;
// pub: el generador de datos de demo (examples/generar_demo.rs, Entrega 10)
// reusa exportar()/importar_texto() de commands::libro — el mismo código
// que usa la app — en vez de reimplementar el formato de exportación.
pub mod commands;
mod composicion;
pub mod herramientas;
mod servidor_url;
mod sincronizacion;
mod sugerencias;

use std::path::PathBuf;

use aplicacion::puertos::IdentificadorDispositivo;
use tauri::Manager;

use commands::libro::ServiciosLibro;
use commands::sincronizacion::{COMANDO_REGISTRAR_GASTO, manejador, manejar_registrar_gasto};
use composicion::{Servicios, ServiciosSesion, VARIABLE_DATOS};
use sincronizacion::ServiciosSincronizacion;

/// Punto de entrada de la aplicación Tauri: configura y abre la ventana
/// principal definida en `tauri.conf.json`.
///
/// Los comandos que la interfaz llama con `invoke('nombre')` se registran
/// aquí con `.invoke_handler(tauri::generate_handler![nombre])`.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let comandos = manejador::<tauri::Wry, _>(tauri::generate_handler![
        commands::ping::ping_servidor,
        commands::cuentas::listar_monedas,
        commands::cuentas::listar_cuentas,
        commands::cuentas::crear_cuenta,
        commands::movimientos::listar_categorias,
        commands::movimientos::crear_categoria,
        commands::movimientos::registrar_movimiento,
        commands::movimientos::corregir_movimiento,
        commands::movimientos::previsualizar_correccion,
        commands::movimientos::previsualizar_movimiento,
        commands::movimientos::detalle_cuenta,
        commands::categorias::renombrar_categoria,
        commands::categorias::archivar_categoria,
        commands::categorias::eliminar_categoria,
        commands::categorias::elegir_categoria_grupo,
        commands::categorias::obtener_categoria_grupo,
        commands::categorias::sugerir_categoria,
        commands::presupuestos::definir_presupuesto,
        commands::presupuestos::quitar_presupuesto,
        commands::presupuestos::listar_presupuestos,
        commands::presupuestos::gasto_por_categoria,
        commands::presupuestos::consultar_avance_presupuestario,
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
        // `registrar_gasto_grupo` ya no se registra desde social.rs: lo
        // atiende la versión con cola de la Entrega 7 (ver abajo).
        commands::social::ver_grupo,
        commands::social::previsualizar_division,
        commands::sincronizacion::sincronizar,
        commands::sincronizacion::estado_sincronizacion,
        commands::sincronizacion::listar_pendientes,
        commands::sincronizacion::elegir_cuenta_grupo,
        commands::sincronizacion::obtener_cuenta_grupo,
        commands::sincronizacion::listar_cola,
        commands::sincronizacion::reiniciar_cursor,
        commands::libro::exportar_libro,
        commands::libro::importar_libro,
        commands::libro::configurar_sincronizacion,
        commands::libro::sincronizar_libro,
        commands::libro::estado_sincronizacion_libro,
        commands::informes::informe_patrimonio,
        commands::informes::informe_gasto_categoria,
        commands::informes::informe_evolucion_mensual,
        commands::informes::version_app,
    ]);

    tauri::Builder::default()
        // Entrega 10: "Acerca de" abre la página del Release en el navegador.
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(move |invoke| {
            // Entrega 7: registrar_gasto_grupo pasa por la cola con
            // Idempotency-Key (ver commands/sincronizacion.rs).
            if invoke.message.command() == COMANDO_REGISTRAR_GASTO {
                return manejar_registrar_gasto(invoke);
            }
            comandos(invoke)
        })
        .setup(|app| {
            #[cfg(target_os = "android")]
            {
                let almacen = android_native_keyring_store::Store::new_with_configuration(
                    &std::collections::HashMap::new(),
                )?;

                keyring_core::set_default_store(almacen);
            }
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
            // tauri.conf.json. `CUENTAS_CLARAS_DATOS` la cambia, para levantar
            // dos instancias en la misma máquina (ver README).
            let directorio_datos = match std::env::var_os(VARIABLE_DATOS) {
                Some(ruta) if !ruta.is_empty() => PathBuf::from(ruta),
                _ => app.path().app_data_dir()?,
            };
            let servicios = Servicios::abrir(&directorio_datos)?;
            let dispositivo = servicios.dispositivo.obtener();
            log::info!("Dispositivo: {dispositivo}");
            app.manage(servicios);
            // Frase y credenciales del libro: un servicio del keyring por
            // dispositivo, así dos instancias no se pisan.
            app.manage(ServiciosLibro::nuevo(&directorio_datos, &dispositivo));
            app.manage(ServiciosSesion::desde_entorno());
            // Después de Servicios: usa la base que este ya creó y migró.
            app.manage(ServiciosSincronizacion::abrir(&directorio_datos)?);
            // Al abrir con sesión, cada 5 minutos y al volver la conexión.
            sincronizacion::iniciar_disparadores(app.handle().clone());
            // Entrega 8: el libro se sincroniza al abrir si hay un destino.
            commands::libro::sincronizar_al_abrir(app.handle().clone());
            // Entrega 9: el índice de la sugerencia se arma en segundo plano.
            commands::categorias::preparar_sugerencias(app.handle().clone());

            // La ventana se crea al final, con todo el estado ya registrado.
            // Si Tauri la creara sola (antes de este setup), en Android la
            // página llamaba a listar_cuentas mientras se creaba la base en el
            // primer arranque y mostraba "No se pudo cargar la información".
            for ventana in &app.config().app.windows {
                tauri::WebviewWindowBuilder::from_config(app.handle(), ventana)?.build()?;
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar la aplicación Tauri");
}
