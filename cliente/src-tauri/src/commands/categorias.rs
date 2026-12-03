//! Comandos Tauri de categorías de la Entrega 9: `renombrar_categoria`,
//! `archivar_categoria`, `eliminar_categoria`, `elegir_categoria_grupo` y
//! `sugerir_categoria`. `listar_categorias` y `crear_categoria` siguen en
//! `movimientos.rs`.
//!
//! Todo es local: ninguno de estos comandos hace peticiones HTTP, y ni las
//! notas ni los nombres de las categorías se escriben en el log.

use aplicacion::casos_uso::{
    ArchivarCategoria, EliminarCategoria, ErrorArchivarCategoria, ErrorEliminarCategoria,
    ErrorRenombrarCategoria, ListarCategorias, RenombrarCategoria,
};
use aplicacion::puertos::IdentificadorDispositivo;
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State};

use super::cuentas::ErrorCampoDto;
use crate::composicion::Servicios;

/// `{ campo, mensaje, ofrecer_archivar? }`. `ofrecer_archivar` solo viaja
/// cuando eliminar no se puede pero archivar sí.
#[derive(Debug, Serialize)]
pub struct ErrorCategoriaDto {
    pub campo: String,
    pub mensaje: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ofrecer_archivar: Option<bool>,
}

impl From<ErrorCampoDto> for ErrorCategoriaDto {
    fn from(error: ErrorCampoDto) -> Self {
        Self {
            campo: error.campo,
            mensaje: error.mensaje,
            ofrecer_archivar: None,
        }
    }
}

fn error(campo: Option<&str>, mensaje: &str) -> ErrorCategoriaDto {
    ErrorCategoriaDto {
        campo: campo.unwrap_or("general").to_string(),
        mensaje: mensaje.to_string(),
        ofrecer_archivar: None,
    }
}

/// `{ categoria_id, ruta, motivo }`; `null` si no hay nada que sugerir.
#[derive(Debug, Serialize, PartialEq)]
pub struct SugerenciaDto {
    pub categoria_id: String,
    /// "Alimentación > Mercado", o solo el nombre si es de primer nivel.
    pub ruta: String,
    pub motivo: String,
}

/// `invoke('renombrar_categoria', { id, nombre })`.
#[tauri::command(rename_all = "snake_case")]
pub fn renombrar_categoria(
    servicios: State<'_, Servicios>,
    id: String,
    nombre: String,
) -> Result<(), ErrorCategoriaDto> {
    renombrar(&servicios, &id, &nombre)
}

/// `invoke('archivar_categoria', { id })`. También archiva sus subcategorías.
#[tauri::command(rename_all = "snake_case")]
pub fn archivar_categoria(
    servicios: State<'_, Servicios>,
    id: String,
) -> Result<(), ErrorCategoriaDto> {
    archivar(&servicios, &id)
}

/// `invoke('eliminar_categoria', { id })`. Solo si nunca tuvo movimientos,
/// presupuesto ni subcategorías; si no, el error trae `ofrecer_archivar`.
#[tauri::command(rename_all = "snake_case")]
pub fn eliminar_categoria(
    servicios: State<'_, Servicios>,
    id: String,
) -> Result<(), ErrorCategoriaDto> {
    eliminar(&servicios, &id)
}

/// `invoke('elegir_categoria_grupo', { grupo_id, categoria_id })`. Con
/// `categoria_id` vacío o `null` el grupo vuelve a "Otros gastos". Es una
/// preferencia local: no es un evento del libro.
#[tauri::command(rename_all = "snake_case")]
pub fn elegir_categoria_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
    categoria_id: Option<String>,
) -> Result<(), ErrorCategoriaDto> {
    elegir_para_grupo(&servicios, &grupo_id, categoria_id.as_deref())
}

/// `invoke('obtener_categoria_grupo', { grupo_id })`: la categoría guardada
/// para el grupo, o `null` si usa "Otros gastos".
#[tauri::command(rename_all = "snake_case")]
pub fn obtener_categoria_grupo(
    servicios: State<'_, Servicios>,
    grupo_id: String,
) -> Result<Option<String>, ErrorCategoriaDto> {
    const NO_SE_PUDO: &str = "No se pudo leer la categoría del grupo.";
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    almacen
        .categoria_de_grupo(&grupo_id)
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO).into())
}

/// `invoke('sugerir_categoria', { texto })`. La interfaz la llama con
/// debounce; con el índice armado tarda microsegundos más la lectura de las
/// categorías activas.
#[tauri::command(rename_all = "snake_case")]
pub fn sugerir_categoria(
    servicios: State<'_, Servicios>,
    texto: String,
) -> Result<Option<SugerenciaDto>, ErrorCategoriaDto> {
    sugerir(&servicios, &texto)
}

/// Arma el índice de la sugerencia sin bloquear el arranque.
pub fn preparar_sugerencias<R: Runtime>(app: AppHandle<R>) {
    std::thread::spawn(move || {
        let servicios = app.state::<Servicios>();
        // Sin detalle: el error de SQLite no trae notas, pero no hace falta.
        if sugerir(&servicios, "").is_err() {
            log::warn!("No se pudo preparar la sugerencia de categoría.");
        }
    });
}

pub(crate) fn renombrar(
    servicios: &Servicios,
    id: &str,
    nombre: &str,
) -> Result<(), ErrorCategoriaDto> {
    const NO_SE_PUDO: &str = "No se pudo renombrar la categoría. Intenta de nuevo.";
    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    RenombrarCategoria::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(id, nombre)
    .map_err(|e| {
        let mensaje = match &e {
            ErrorRenombrarCategoria::CategoriaNoExiste => {
                "Esta categoría ya no existe.".to_string()
            }
            ErrorRenombrarCategoria::CategoriaEliminada => {
                "No se puede renombrar una categoría eliminada.".to_string()
            }
            ErrorRenombrarCategoria::NombreVacio => {
                "El nombre de la categoría no puede estar vacío.".to_string()
            }
            ErrorRenombrarCategoria::NombreRepetido { nombre } => {
                format!("Ya hay una categoría hermana llamada «{nombre}».")
            }
            ErrorRenombrarCategoria::Almacen(detalle) => {
                return ErrorCampoDto::general(detalle, NO_SE_PUDO).into();
            }
        };
        error(e.campo(), &mensaje)
    })
}

pub(crate) fn archivar(servicios: &Servicios, id: &str) -> Result<(), ErrorCategoriaDto> {
    const NO_SE_PUDO: &str = "No se pudo archivar la categoría. Intenta de nuevo.";
    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    ArchivarCategoria::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(id)
    .map_err(|e| {
        let mensaje = match &e {
            ErrorArchivarCategoria::CategoriaNoExiste => "Esta categoría ya no existe.",
            ErrorArchivarCategoria::CategoriaEliminada => {
                "No se puede archivar una categoría eliminada."
            }
            ErrorArchivarCategoria::Almacen(detalle) => {
                return ErrorCampoDto::general(detalle, NO_SE_PUDO).into();
            }
        };
        error(e.campo(), mensaje)
    })
}

pub(crate) fn eliminar(servicios: &Servicios, id: &str) -> Result<(), ErrorCategoriaDto> {
    const NO_SE_PUDO: &str = "No se pudo eliminar la categoría. Intenta de nuevo.";
    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    EliminarCategoria::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(id)
    .map(|_| ())
    .map_err(|e| {
        let mensaje = match &e {
            ErrorEliminarCategoria::CategoriaNoExiste => "Esta categoría ya no existe.",
            ErrorEliminarCategoria::TieneMovimientos => {
                "No se puede eliminar porque tiene movimientos. Puedes archivarla: deja de aparecer al registrar y los informes la conservan."
            }
            ErrorEliminarCategoria::TienePresupuestos => {
                "No se puede eliminar porque tiene o tuvo un presupuesto. Puedes archivarla."
            }
            ErrorEliminarCategoria::TieneSubcategorias => {
                "No se puede eliminar porque tiene subcategorías. Puedes archivarla junto con ellas."
            }
            ErrorEliminarCategoria::Almacen(detalle) => {
                return ErrorCampoDto::general(detalle, NO_SE_PUDO).into();
            }
        };
        ErrorCategoriaDto {
            ofrecer_archivar: e.ofrecer_archivar().then_some(true),
            ..error(e.campo(), mensaje)
        }
    })
}

pub(crate) fn elegir_para_grupo(
    servicios: &Servicios,
    grupo_id: &str,
    categoria_id: Option<&str>,
) -> Result<(), ErrorCategoriaDto> {
    const NO_SE_PUDO: &str = "No se pudo guardar la categoría del grupo. Intenta de nuevo.";
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;

    // La categoría se guarda en la fila de la cuenta elegida: sin cuenta no
    // hay dónde guardarla, y el almacén lo ignoraría en silencio.
    let cuenta = almacen
        .cuenta_de_grupo(grupo_id)
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    if cuenta.is_none() {
        return Err(error(
            Some("grupo_id"),
            "Primero elige la cuenta donde se aplican los gastos de este grupo.",
        ));
    }

    let categoria_id = categoria_id.map(str::trim).filter(|id| !id.is_empty());
    if let Some(id) = categoria_id {
        let disponibles = ListarCategorias::nuevo(&*almacen)
            .ejecutar()
            .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
        match disponibles.iter().find(|c| c.id == id) {
            None => {
                return Err(error(
                    Some("categoria_id"),
                    "Esa categoría no existe o está archivada.",
                ));
            }
            Some(c) if c.tipo != "gasto" => {
                return Err(error(Some("categoria_id"), "Elige una categoría de gasto."));
            }
            Some(_) => {}
        }
    }

    almacen
        .asignar_categoria_a_grupo(grupo_id, categoria_id)
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO).into())
}

pub(crate) fn sugerir(
    servicios: &Servicios,
    texto: &str,
) -> Result<Option<SugerenciaDto>, ErrorCategoriaDto> {
    const NO_SE_PUDO: &str = "No se pudo sugerir una categoría.";
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    let mut sugerencias = servicios
        .sugerencias
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;

    // El error de SQLite no lleva el texto, pero tampoco se loguea: la
    // sugerencia falla en silencio y el usuario elige a mano.
    let sugerencia = sugerencias
        .sugerir(&almacen, &servicios.dispositivo.obtener(), texto)
        .map_err(|_| error(None, NO_SE_PUDO))?;

    Ok(sugerencia.map(|s| SugerenciaDto {
        categoria_id: s.categoria_id,
        ruta: s.ruta,
        motivo: s.motivo,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::cuentas::crear as crear_cuenta;
    use crate::commands::movimientos::{crear as crear_categoria, listar, registrar};
    use aplicacion::casos_uso::{
        SolicitudCrearCategoria, SolicitudCrearCuenta, SolicitudRegistrarMovimiento,
    };

    fn cuenta(servicios: &Servicios) -> String {
        crear_cuenta(
            servicios,
            SolicitudCrearCuenta {
                nombre: "Banco".to_string(),
                tipo: "banco".to_string(),
                moneda: "VES".to_string(),
                saldo_inicial: "100000.00".to_string(),
            },
        )
        .unwrap()
        .id
    }

    fn categoria(servicios: &Servicios, nombre: &str, padre_id: Option<&str>) -> String {
        crear_categoria(
            servicios,
            SolicitudCrearCategoria {
                nombre: nombre.to_string(),
                tipo: "gasto".to_string(),
                padre_id: padre_id.map(str::to_string),
            },
        )
        .unwrap()
        .id
    }

    fn gasto(servicios: &Servicios, cuenta_id: &str, categoria_id: &str, nota: &str) {
        registrar(
            servicios,
            SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_id.to_string(),
                tipo: "gasto".to_string(),
                monto: "10.00".to_string(),
                fecha: "2026-11-10".to_string(),
                categoria_id: categoria_id.to_string(),
                nota: Some(nota.to_string()),
            },
        )
        .unwrap();
    }

    #[test]
    fn eliminar_con_movimientos_ofrece_archivar_y_archivar_la_saca_del_listado() {
        let servicios = Servicios::en_memoria();
        let c = cuenta(&servicios);
        let mascotas = categoria(&servicios, "Mascotas", None);
        gasto(&servicios, &c, &mascotas, "Perrarina");

        let e = eliminar(&servicios, &mascotas).unwrap_err();
        assert_eq!(e.ofrecer_archivar, Some(true));
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["ofrecer_archivar"], true);

        archivar(&servicios, &mascotas).unwrap();
        assert!(
            !listar(&servicios, false)
                .unwrap()
                .iter()
                .any(|x| x.id == mascotas)
        );
        let todas = listar(&servicios, true).unwrap();
        assert!(todas.iter().any(|x| x.id == mascotas && x.archivada));
    }

    #[test]
    fn eliminar_una_categoria_vacia_no_ofrece_archivar() {
        let servicios = Servicios::en_memoria();
        let vacia = categoria(&servicios, "Vacía", None);
        eliminar(&servicios, &vacia).unwrap();
        assert!(
            !listar(&servicios, true)
                .unwrap()
                .iter()
                .any(|x| x.id == vacia)
        );

        let e = eliminar(&servicios, "no-existe").unwrap_err();
        assert_eq!(e.ofrecer_archivar, None);
        assert!(
            serde_json::to_value(&e)
                .unwrap()
                .get("ofrecer_archivar")
                .is_none()
        );
    }

    #[test]
    fn renombrar_a_un_nombre_de_hermana_falla_en_el_campo_nombre() {
        let servicios = Servicios::en_memoria();
        let mascotas = categoria(&servicios, "Mascotas", None);
        renombrar(&servicios, &mascotas, "Animales").unwrap();
        let e = renombrar(&servicios, &mascotas, "  salud ").unwrap_err();
        assert_eq!(e.campo, "nombre");
    }

    #[test]
    fn sugiere_lo_que_el_usuario_eligio_antes_y_nunca_una_archivada() {
        let servicios = Servicios::en_memoria();
        let c = cuenta(&servicios);
        let mercado = categoria(&servicios, "Mercado", Some("cat-alimentacion"));

        // Arma el índice antes del gasto: el gasto entra por `agregar`.
        assert_eq!(sugerir(&servicios, "nada que ver").unwrap(), None);
        gasto(&servicios, &c, &mercado, "Mercado del sábado");

        let s = sugerir(&servicios, "mercado del sabado").unwrap().unwrap();
        assert_eq!(s.categoria_id, mercado);
        assert_eq!(s.ruta, "Alimentación > Mercado");
        assert_eq!(s.motivo, "la usaste en 'Mercado del sábado'");

        archivar(&servicios, &mercado).unwrap();
        let s = sugerir(&servicios, "mercado del sabado").unwrap();
        assert_ne!(s.map(|s| s.categoria_id), Some(mercado));
    }

    /// Banco: `cargo test --release --lib -- --ignored banco_50000 --nocapture`.
    #[test]
    #[ignore]
    fn banco_50000_movimientos_sugerencia_y_registro_con_avisos() {
        use aplicacion::puertos::{
            AlmacenEventos, DatosEvento, EventoLibro, IdentificadorDispositivo,
        };
        use dominio::libro::{MovimientoRegistrado, TipoMovimiento};
        use std::time::Instant;

        let servicios = Servicios::en_memoria();
        let c = cuenta(&servicios);
        let dispositivo = servicios.dispositivo.obtener();
        {
            let mut almacen = servicios.almacen.lock().unwrap();
            for i in 0..50_000 {
                let categoria = ["cat-alimentacion", "cat-salud", "cat-transporte"][i % 3];
                almacen
                    .guardar(EventoLibro {
                        id: format!("mov-{i:05}"),
                        momento: format!("2026-11-01T00:00:{:02}Z", i % 60),
                        dispositivo_origen: dispositivo.clone(),
                        datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                            movimiento_id: format!("mov-{i:05}"),
                            cuenta_id: c.clone(),
                            tipo: TipoMovimiento::Gasto,
                            monto: "1.00".to_string(),
                            fecha: format!("2026-{:02}-{:02}", 1 + i % 11, 1 + i % 28),
                            categoria_id: categoria.to_string(),
                            nota: Some(format!("compra numero {i} en tienda {}", i % 500)),
                        }),
                    })
                    .unwrap();
            }
        }

        let inicio = Instant::now();
        sugerir(&servicios, "").unwrap();
        println!("armar el índice: {:?}", inicio.elapsed());

        let inicio = Instant::now();
        for texto in ["tienda 42", "compra", "farmacia", "zzz"] {
            sugerir(&servicios, texto).unwrap();
        }
        let por_tecla = inicio.elapsed() / 4;
        println!("sugerir (por consulta): {por_tecla:?}");
        assert!(por_tecla.as_millis() < 200);

        crate::commands::presupuestos::definir(
            &servicios,
            "cat-salud".to_string(),
            "100000.00".to_string(),
            None,
        )
        .unwrap();
        let inicio = Instant::now();
        gasto(&servicios, &c, "cat-salud", "Consulta");
        let registro = inicio.elapsed();
        println!("registrar con avisos: {registro:?}");
        assert!(registro.as_millis() < 1000);
    }

    #[test]
    fn el_indice_armado_despues_lee_el_historial_de_la_base() {
        let servicios = Servicios::en_memoria();
        let c = cuenta(&servicios);
        gasto(&servicios, &c, "cat-salud", "Consulta con la doctora Pérez");

        let s = sugerir(&servicios, "doctora perez").unwrap().unwrap();
        assert_eq!(s.categoria_id, "cat-salud");
    }

    #[test]
    fn la_categoria_del_grupo_necesita_cuenta_y_ser_de_gasto() {
        let servicios = Servicios::en_memoria();
        let e = elegir_para_grupo(&servicios, "grupo-1", Some("cat-salud")).unwrap_err();
        assert_eq!(e.campo, "grupo_id");
    }

    /// Logger que guarda todo lo que se escribe en el proceso de pruebas.
    struct LogCapturado(std::sync::Mutex<Vec<String>>);

    impl log::Log for LogCapturado {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, registro: &log::Record) {
            if let Ok(mut lineas) = self.0.lock() {
                lineas.push(registro.args().to_string());
            }
        }
        fn flush(&self) {}
    }

    #[test]
    fn el_texto_de_las_compras_no_llega_al_log() {
        static LOG: std::sync::OnceLock<&'static LogCapturado> = std::sync::OnceLock::new();
        let log = *LOG.get_or_init(|| {
            let log: &'static LogCapturado =
                Box::leak(Box::new(LogCapturado(std::sync::Mutex::new(Vec::new()))));
            log::set_logger(log).expect("otra prueba ya instaló un logger");
            log::set_max_level(log::LevelFilter::Trace);
            log
        });

        const MARCA: &str = "Farmacia Marca-Secreta-7731";
        let servicios = Servicios::en_memoria();
        let c = cuenta(&servicios);
        crate::commands::presupuestos::definir(
            &servicios,
            "cat-salud".to_string(),
            "5.00".to_string(),
            None,
        )
        .unwrap();
        gasto(&servicios, &c, "cat-salud", MARCA);
        sugerir(&servicios, MARCA).unwrap();
        // Un error de validación con la nota tampoco la escribe.
        let _ = registrar(
            &servicios,
            SolicitudRegistrarMovimiento {
                cuenta_id: c.clone(),
                tipo: "gasto".to_string(),
                monto: "no es un monto".to_string(),
                fecha: "2026-11-10".to_string(),
                categoria_id: "cat-salud".to_string(),
                nota: Some(MARCA.to_string()),
            },
        );

        let lineas = log.0.lock().unwrap();
        assert!(
            lineas.iter().all(|linea| !linea.contains("Marca-Secreta")),
            "{lineas:?}"
        );
    }
}
