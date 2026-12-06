//! Comandos Tauri de la Entrega 3: `listar_categorias`, `crear_categoria`,
//! `registrar_movimiento`, `corregir_movimiento` y `detalle_cuenta`.
//!
//! Igual que en `cuentas.rs`, cada comando toma las piezas de la raíz de
//! composición y llama al caso de uso; los `...Dto` son el contrato con la
//! interfaz y los montos viajan siempre como texto.

use aplicacion::casos_uso::{
    CategoriaListada, CorregirMovimiento, CrearCategoria, DetalleCuenta, ErrorCorregirMovimiento,
    ErrorCrearCategoria, ErrorRegistrarMovimiento, ListarCategorias, MovimientoDetalle,
    RegistrarMovimiento, ResultadoRegistrarMovimiento, SolicitudCorregirMovimiento,
    SolicitudCrearCategoria, SolicitudRegistrarMovimiento,
};
use dominio::libro::{Ajuste, Categoria, TipoMovimiento};
use serde::Serialize;
use tauri::State;

use super::cuentas::ErrorCampoDto;
use super::presupuestos::{AvisoDto, avisos_al_registrar, informe_del_mes};
use crate::composicion::Servicios;

#[derive(Debug, Clone, Serialize)]
pub struct CategoriaDto {
    pub id: String,
    pub nombre: String,
    /// "ingreso" o "gasto".
    pub tipo: String,
    pub padre_id: Option<String>,
    pub archivada: bool,
    /// Hermana con el mismo nombre tras sincronizar: el usuario archiva una.
    pub duplicada: bool,
}

/// Movimiento recién registrado. El monto es positivo; el signo lo da `tipo`.
/// `saldo_negativo` es la advertencia de que la cuenta quedó en negativo
/// (el movimiento se registra igual).
#[derive(Debug, Serialize)]
pub struct MovimientoDto {
    pub id: String,
    pub cuenta_id: String,
    pub categoria_id: String,
    pub tipo: String,
    pub monto: String,
    pub fecha: String,
    pub saldo_resultante: String,
    pub saldo_negativo: bool,
    /// Presupuestos que este gasto hizo cruzar (umbral o límite). Nunca
    /// bloquean el registro.
    pub avisos: Vec<AvisoDto>,
}

/// Ajuste creado al corregir. `diferencia` es su efecto en el saldo, con
/// signo ("-20.00" baja el saldo).
#[derive(Debug, Serialize)]
pub struct AjusteDto {
    pub id: String,
    pub cuenta_id: String,
    pub movimiento_original_id: String,
    pub monto_correcto: String,
    pub diferencia: String,
    pub fecha: String,
}

/// Una fila del historial. `tipo` es "ingreso", "gasto" o "ajuste" y
/// `monto` ya trae el signo de su efecto en el saldo ("+800.00", "-500.00").
#[derive(Debug, Serialize)]
pub struct MovimientoDetalleDto {
    pub id: String,
    pub fecha: String,
    pub tipo: String,
    pub categoria: String,
    pub nota: Option<String>,
    pub monto: String,
    pub corregido: bool,
    pub es_ajuste: bool,
    pub es_gasto_grupo: bool,
    pub movimiento_original_id: Option<String>,
    /// Solo en los que se pueden corregir: el monto con sus correcciones,
    /// sin signo. Es el "monto actual" que muestra el diálogo de corregir.
    pub monto_vigente: Option<String>,
}

/// Respuesta de `previsualizar_movimiento`.
#[derive(Debug, Serialize, PartialEq)]
pub struct PrevisualizacionMovimientoDto {
    pub saldo_actual: String,
    pub saldo_resultante: String,
    /// El saldo queda por debajo de cero (en cero no).
    pub queda_negativo: bool,
}

/// Respuesta de `previsualizar_correccion`.
#[derive(Debug, Serialize, PartialEq)]
pub struct PrevisualizacionCorreccionDto {
    /// Efecto en el saldo, con signo ("-30.00" lo baja).
    pub diferencia: String,
    pub saldo_actual: String,
    pub saldo_resultante: String,
    /// La corrección baja el saldo y lo deja por debajo de cero.
    pub queda_negativo: bool,
}

#[derive(Debug, Serialize)]
pub struct DetalleCuentaDto {
    pub id: String,
    pub nombre: String,
    pub tipo: String,
    pub moneda: String,
    pub saldo_actual: String,
    pub saldo_inicial: String,
    pub total_ingresos: String,
    pub total_gastos: String,
    pub total_ajustes: String,
    /// Más reciente primero.
    pub movimientos: Vec<MovimientoDetalleDto>,
}

/// `invoke('listar_categorias', { incluir_archivadas? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn listar_categorias(
    servicios: State<'_, Servicios>,
    incluir_archivadas: Option<bool>,
) -> Result<Vec<CategoriaDto>, ErrorCampoDto> {
    listar(&servicios, incluir_archivadas.unwrap_or(false))
}

/// `invoke('crear_categoria', { nombre, tipo?, padre_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn crear_categoria(
    servicios: State<'_, Servicios>,
    nombre: String,
    tipo: Option<String>,
    padre_id: Option<String>,
) -> Result<CategoriaDto, ErrorCampoDto> {
    crear(
        &servicios,
        SolicitudCrearCategoria {
            nombre,
            tipo: tipo.unwrap_or_default(),
            padre_id,
        },
    )
}

/// `invoke('registrar_movimiento', { cuenta_id, tipo, categoria_id, monto, fecha, nota })`.
/// La moneda no viaja: el caso de uso la toma de la cuenta.
#[tauri::command(rename_all = "snake_case")]
pub fn registrar_movimiento(
    servicios: State<'_, Servicios>,
    cuenta_id: String,
    tipo: String,
    categoria_id: String,
    monto: String,
    fecha: String,
    nota: Option<String>,
) -> Result<MovimientoDto, ErrorCampoDto> {
    registrar(
        &servicios,
        SolicitudRegistrarMovimiento {
            cuenta_id,
            tipo,
            monto,
            fecha,
            categoria_id,
            nota,
        },
    )
}

/// `invoke('previsualizar_movimiento', { cuenta_id, tipo, monto })`. No
/// guarda nada; con un monto todavía inválido llega un error en "monto".
#[tauri::command(rename_all = "snake_case")]
pub fn previsualizar_movimiento(
    servicios: State<'_, Servicios>,
    cuenta_id: String,
    tipo: String,
    monto: String,
) -> Result<PrevisualizacionMovimientoDto, ErrorCampoDto> {
    const NO_SE_PUDO: &str = "No se pudo calcular el saldo. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    let vista = RegistrarMovimiento::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .previsualizar_saldo(&cuenta_id, &tipo, monto.trim())
    .map_err(|e| match &e {
        ErrorRegistrarMovimiento::Movimiento(m) => de_campo(e.campo(), m.to_string()),
        _ => ErrorCampoDto::general(&e, NO_SE_PUDO),
    })?;

    Ok(PrevisualizacionMovimientoDto {
        saldo_actual: vista.saldo_actual.cantidad().to_string(),
        saldo_resultante: vista.saldo_resultante.cantidad().to_string(),
        queda_negativo: vista.saldo_negativo,
    })
}

/// `invoke('previsualizar_correccion', { movimiento_id, monto_correcto })`.
/// No guarda nada; si el monto no es válido llega el mismo error que al
/// corregir.
#[tauri::command(rename_all = "snake_case")]
pub fn previsualizar_correccion(
    servicios: State<'_, Servicios>,
    movimiento_id: String,
    monto_correcto: String,
) -> Result<PrevisualizacionCorreccionDto, ErrorCampoDto> {
    previsualizar(
        &servicios,
        SolicitudCorregirMovimiento {
            movimiento_id,
            monto_correcto,
        },
    )
}

/// `invoke('corregir_movimiento', { movimiento_id, monto_correcto })`.
#[tauri::command(rename_all = "snake_case")]
pub fn corregir_movimiento(
    servicios: State<'_, Servicios>,
    movimiento_id: String,
    monto_correcto: String,
) -> Result<AjusteDto, ErrorCampoDto> {
    corregir(
        &servicios,
        SolicitudCorregirMovimiento {
            movimiento_id,
            monto_correcto,
        },
    )
}

/// `invoke('detalle_cuenta', { cuenta_id })`.
#[tauri::command(rename_all = "snake_case")]
pub fn detalle_cuenta(
    servicios: State<'_, Servicios>,
    cuenta_id: String,
) -> Result<DetalleCuentaDto, ErrorCampoDto> {
    detalle(&servicios, &cuenta_id)
}

pub(crate) fn listar(
    servicios: &Servicios,
    incluir_archivadas: bool,
) -> Result<Vec<CategoriaDto>, ErrorCampoDto> {
    const NO_SE_PUDO_LEER: &str = "No se pudieron cargar las categorías. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    let categorias = ListarCategorias::nuevo(&*almacen)
        .ejecutar_con_archivadas(incluir_archivadas)
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;

    Ok(categorias
        .into_iter()
        .map(
            |CategoriaListada {
                 id,
                 nombre,
                 tipo,
                 padre_id,
                 archivada,
                 duplicada,
             }| CategoriaDto {
                id,
                nombre,
                tipo,
                padre_id,
                archivada,
                duplicada,
            },
        )
        .collect())
}

pub(crate) fn crear(
    servicios: &Servicios,
    solicitud: SolicitudCrearCategoria,
) -> Result<CategoriaDto, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo guardar la categoría. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;
    let categoria = CrearCategoria::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(solicitud)
    .map_err(|error| {
        let mensaje = match &error {
            ErrorCrearCategoria::NombreVacio => {
                "El nombre de la categoría no puede estar vacío.".to_string()
            }
            ErrorCrearCategoria::NombreRepetido { nombre } => {
                format!("Ya tienes una categoría de este tipo llamada «{nombre}».")
            }
            ErrorCrearCategoria::TipoDesconocido { .. } => {
                "Elige si la categoría es de ingreso o de gasto.".to_string()
            }
            ErrorCrearCategoria::PadreNoExiste => {
                "La categoría principal seleccionada no existe.".to_string()
            }
            ErrorCrearCategoria::PadreNoDisponible => {
                "No puedes crear subcategorías dentro de una categoría archivada o eliminada."
                    .to_string()
            }
            ErrorCrearCategoria::TercerNivel => {
                "Solo se permiten categorías y subcategorías, no un tercer nivel.".to_string()
            }
            ErrorCrearCategoria::TipoDistintoAlPadre => {
                "La subcategoría debe tener el mismo tipo que su categoría principal.".to_string()
            }
            ErrorCrearCategoria::Almacen(e) => {
                return ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR);
            }
        };
        de_campo(error.campo(), mensaje)
    })?;

    Ok(categoria_a_dto(&categoria))
}

pub(crate) fn registrar(
    servicios: &Servicios,
    solicitud: SolicitudRegistrarMovimiento,
) -> Result<MovimientoDto, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo guardar el movimiento. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;

    // El aviso se decide al registrar: estado del mes antes y después del
    // gasto. Si el cálculo falla, el gasto se registra igual, sin avisos.
    let es_gasto = solicitud.tipo.trim() == "gasto";
    let mes = solicitud
        .fecha
        .trim()
        .get(..7)
        .unwrap_or_default()
        .to_string();
    let antes = if es_gasto {
        informe_del_mes(&*almacen, &mes).filter(|informe| !informe.presupuestos.is_empty())
    } else {
        None
    };
    let nota = solicitud.nota.clone();

    let resultado = RegistrarMovimiento::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(solicitud)
    .map_err(|error| {
        let mensaje = match &error {
            ErrorRegistrarMovimiento::CuentaNoExiste { .. } => {
                "La cuenta ya no existe. Vuelve a Mis cuentas.".to_string()
            }
            ErrorRegistrarMovimiento::CategoriaNoExiste { .. } => {
                "Elige una categoría.".to_string()
            }
            ErrorRegistrarMovimiento::TipoDesconocido { .. } => {
                "Elige si es un ingreso o un gasto.".to_string()
            }
            ErrorRegistrarMovimiento::Cuenta(e) => e.to_string(),
            ErrorRegistrarMovimiento::Movimiento(e) => e.to_string(),
            ErrorRegistrarMovimiento::Monto(e) => {
                return ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR);
            }
            ErrorRegistrarMovimiento::Almacen(e) => {
                return ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR);
            }
        };
        de_campo(error.campo(), mensaje)
    })?;

    let avisos = match &antes {
        Some(antes) => informe_del_mes(&*almacen, &mes)
            .map(|despues| avisos_al_registrar(antes, &despues))
            .unwrap_or_default(),
        None => Vec::new(),
    };

    // Un gasto a mano con nota alimenta la sugerencia: así gana la categoría
    // que el usuario corrigió frente al diccionario.
    if resultado.movimiento.tipo() == TipoMovimiento::Gasto
        && let Ok(mut sugerencias) = servicios.sugerencias.lock()
    {
        sugerencias.agregar(nota.as_deref(), resultado.movimiento.categoria_id().valor());
    }

    let mut dto = movimiento_a_dto(&resultado);
    dto.avisos = avisos;
    Ok(dto)
}

fn corregir(
    servicios: &Servicios,
    solicitud: SolicitudCorregirMovimiento,
) -> Result<AjusteDto, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo guardar la corrección. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;
    let ajuste = CorregirMovimiento::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(solicitud)
    .map_err(|error| error_correccion(error, NO_SE_PUDO_GUARDAR))?;

    Ok(ajuste_a_dto(&ajuste))
}

fn previsualizar(
    servicios: &Servicios,
    solicitud: SolicitudCorregirMovimiento,
) -> Result<PrevisualizacionCorreccionDto, ErrorCampoDto> {
    const NO_SE_PUDO: &str = "No se pudo calcular la corrección. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    let vista = CorregirMovimiento::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .previsualizar(&solicitud)
    .map_err(|error| error_correccion(error, NO_SE_PUDO))?;

    Ok(PrevisualizacionCorreccionDto {
        diferencia: vista.diferencia,
        saldo_actual: vista.saldo_actual,
        saldo_resultante: vista.saldo_resultante,
        queda_negativo: vista.queda_negativo,
    })
}

fn error_correccion<E: std::fmt::Debug>(
    error: ErrorCorregirMovimiento<E>,
    no_se_pudo: &str,
) -> ErrorCampoDto {
    let mensaje = match &error {
        // Un ajuste no es un MovimientoRegistrado, así que intentar
        // corregirlo también cae aquí.
        ErrorCorregirMovimiento::MovimientoNoExiste { .. } => {
            "Este movimiento no existe o es un ajuste, que no se puede corregir.".to_string()
        }
        ErrorCorregirMovimiento::MovimientoDeGrupo { .. } => {
            "Los gastos de grupo no se pueden corregir desde aquí.".to_string()
        }
        ErrorCorregirMovimiento::CuentaNoExiste { .. } => {
            "La cuenta de este movimiento ya no existe.".to_string()
        }
        ErrorCorregirMovimiento::Cuenta(e) => e.to_string(),
        ErrorCorregirMovimiento::Movimiento(e) => e.to_string(),
        ErrorCorregirMovimiento::Almacen(e) => {
            return ErrorCampoDto::general(e, no_se_pudo);
        }
    };
    de_campo(error.campo(), mensaje)
}

fn detalle(servicios: &Servicios, cuenta_id: &str) -> Result<DetalleCuentaDto, ErrorCampoDto> {
    const NO_SE_PUDO_LEER: &str = "No se pudo cargar el detalle de la cuenta. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    let resultado = DetalleCuenta::nuevo(&*almacen)
        .ejecutar(cuenta_id)
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;

    Ok(DetalleCuentaDto {
        id: resultado.id,
        nombre: resultado.nombre,
        tipo: resultado.tipo,
        moneda: resultado.moneda,
        saldo_actual: resultado.saldo_actual,
        saldo_inicial: resultado.saldo_inicial,
        total_ingresos: resultado.total_ingresos,
        total_gastos: resultado.total_gastos,
        total_ajustes: resultado.total_ajustes,
        movimientos: resultado
            .movimientos
            .into_iter()
            .map(|m: MovimientoDetalle| MovimientoDetalleDto {
                id: m.id,
                fecha: m.fecha,
                tipo: m.tipo,
                categoria: m.categoria,
                nota: m.nota,
                monto: m.monto,
                corregido: m.corregido,
                es_ajuste: m.es_ajuste,
                es_gasto_grupo: m.es_gasto_grupo,
                movimiento_original_id: m.movimiento_original_id,
                monto_vigente: m.monto_vigente,
            })
            .collect(),
    })
}

/// Los casos de uso dicen el campo cuando el error es de uno; si no, va arriba
/// del formulario como "general".
fn de_campo(campo: Option<&str>, mensaje: String) -> ErrorCampoDto {
    ErrorCampoDto {
        campo: campo.unwrap_or("general").to_string(),
        mensaje,
    }
}

fn codigo_tipo(tipo: TipoMovimiento) -> &'static str {
    match tipo {
        TipoMovimiento::Ingreso => "ingreso",
        TipoMovimiento::Gasto => "gasto",
    }
}

fn categoria_a_dto(categoria: &Categoria) -> CategoriaDto {
    CategoriaDto {
        id: categoria.id().valor().to_string(),
        nombre: categoria.nombre().to_string(),
        tipo: codigo_tipo(categoria.tipo()).to_string(),
        padre_id: categoria.padre_id().map(str::to_string),
        archivada: false,
        duplicada: false,
    }
}

fn movimiento_a_dto(resultado: &ResultadoRegistrarMovimiento) -> MovimientoDto {
    let movimiento = &resultado.movimiento;
    MovimientoDto {
        id: movimiento.id().valor().to_string(),
        cuenta_id: movimiento.cuenta_id().valor().to_string(),
        categoria_id: movimiento.categoria_id().valor().to_string(),
        tipo: codigo_tipo(movimiento.tipo()).to_string(),
        monto: movimiento.monto().cantidad().to_string(),
        fecha: movimiento.fecha().to_string(),
        saldo_resultante: resultado.saldo_resultante.cantidad().to_string(),
        saldo_negativo: resultado.saldo_negativo,
        avisos: Vec::new(),
    }
}

fn ajuste_a_dto(ajuste: &Ajuste) -> AjusteDto {
    AjusteDto {
        id: ajuste.id().valor().to_string(),
        cuenta_id: ajuste.cuenta_id().valor().to_string(),
        movimiento_original_id: ajuste.original_id().valor().to_string(),
        monto_correcto: ajuste.monto_correcto().cantidad().to_string(),
        diferencia: ajuste.diferencia().cantidad().to_string(),
        fecha: ajuste.fecha().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::cuentas::{crear as crear_cuenta, listar as listar_cuentas};
    use aplicacion::casos_uso::SolicitudCrearCuenta;
    use aplicacion::{
        fakes::{
            AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
        },
        puertos::{AlmacenEventos, DatosEvento},
    };

    fn cuenta(servicios: &Servicios, saldo: &str) -> String {
        crear_cuenta(
            servicios,
            SolicitudCrearCuenta {
                nombre: "Billetera".to_string(),
                tipo: "billetera".to_string(),
                moneda: "USD".to_string(),
                saldo_inicial: saldo.to_string(),
            },
        )
        .unwrap()
        .id
    }

    fn movimiento(
        cuenta_id: &str,
        tipo: &str,
        categoria: &str,
        monto: &str,
        fecha: &str,
    ) -> SolicitudRegistrarMovimiento {
        SolicitudRegistrarMovimiento {
            cuenta_id: cuenta_id.to_string(),
            tipo: tipo.to_string(),
            monto: monto.to_string(),
            fecha: fecha.to_string(),
            categoria_id: categoria.to_string(),
            nota: None,
        }
    }

    #[test]
    fn registra_corrige_y_el_detalle_y_la_lista_muestran_el_saldo() {
        let servicios = Servicios::en_memoria();
        let cuenta_id = cuenta(&servicios, "1000");

        registrar(
            &servicios,
            movimiento(&cuenta_id, "ingreso", "cat-salario", "800", "2026-01-10"),
        )
        .unwrap();
        let gasto = registrar(
            &servicios,
            movimiento(&cuenta_id, "gasto", "cat-alimentacion", "500", "2026-01-11"),
        )
        .unwrap();
        assert_eq!(gasto.monto, "500.00");
        assert_eq!(gasto.tipo, "gasto");
        assert_eq!(gasto.saldo_resultante, "1300.00");
        assert!(!gasto.saldo_negativo);

        let ajuste = corregir(
            &servicios,
            SolicitudCorregirMovimiento {
                movimiento_id: gasto.id.clone(),
                monto_correcto: "50".to_string(),
            },
        )
        .unwrap();
        assert_eq!(ajuste.movimiento_original_id, gasto.id);
        assert_eq!(ajuste.diferencia, "450.00", "un gasto menor sube el saldo");

        let detalle = detalle(&servicios, &cuenta_id).unwrap();
        assert_eq!(detalle.saldo_actual, "1750.00");
        assert_eq!(detalle.movimientos.len(), 3);
        let original = detalle
            .movimientos
            .iter()
            .find(|m| m.id == gasto.id)
            .unwrap();
        assert!(original.corregido);
        let fila_ajuste = detalle.movimientos.iter().find(|m| m.es_ajuste).unwrap();
        assert_eq!(
            fila_ajuste.movimiento_original_id.as_deref(),
            Some(gasto.id.as_str())
        );

        let listado = listar_cuentas(&servicios).unwrap();
        assert_eq!(listado.cuentas[0].saldo, "1750.00");
    }

    #[test]
    fn los_errores_de_registrar_indican_su_campo() {
        let servicios = Servicios::en_memoria();
        let cuenta_id = cuenta(&servicios, "0");
        let campo = |s| registrar(&servicios, s).unwrap_err().campo;

        assert_eq!(
            campo(movimiento(
                &cuenta_id,
                "gasto",
                "cat-alimentacion",
                "0",
                "2026-01-10"
            )),
            "monto"
        );
        assert_eq!(
            campo(movimiento(
                &cuenta_id,
                "gasto",
                "cat-alimentacion",
                "1.234",
                "2026-01-10"
            )),
            "monto"
        );
        assert_eq!(
            campo(movimiento(
                &cuenta_id,
                "gasto",
                "cat-alimentacion",
                "10",
                "2999-01-01"
            )),
            "fecha"
        );
        assert_eq!(
            campo(movimiento(
                &cuenta_id,
                "gasto",
                "cat-salario",
                "10",
                "2026-01-10"
            )),
            "categoria"
        );
        assert_eq!(
            campo(movimiento(
                &cuenta_id,
                "gasto",
                "cat-no-existe",
                "10",
                "2026-01-10"
            )),
            "categoria"
        );
        assert_eq!(
            campo(movimiento(
                &cuenta_id,
                "prestamo",
                "cat-salario",
                "10",
                "2026-01-10"
            )),
            "tipo"
        );
        assert_eq!(
            campo(movimiento(
                "no-existe",
                "gasto",
                "cat-alimentacion",
                "10",
                "2026-01-10"
            )),
            "cuenta"
        );
    }

    #[test]
    fn no_se_puede_corregir_un_ajuste() {
        let servicios = Servicios::en_memoria();
        let cuenta_id = cuenta(&servicios, "100");
        let gasto = registrar(
            &servicios,
            movimiento(&cuenta_id, "gasto", "cat-transporte", "20", "2026-01-10"),
        )
        .unwrap();
        let ajuste = corregir(
            &servicios,
            SolicitudCorregirMovimiento {
                movimiento_id: gasto.id,
                monto_correcto: "25".to_string(),
            },
        )
        .unwrap();

        let error = corregir(
            &servicios,
            SolicitudCorregirMovimiento {
                movimiento_id: ajuste.id,
                monto_correcto: "30".to_string(),
            },
        )
        .unwrap_err();
        assert_eq!(error.campo, "movimiento");
    }

    #[test]
    fn crea_categorias_sin_repetir_nombre_entre_hermanas() {
        let servicios = Servicios::en_memoria();

        let creada = crear(
            &servicios,
            SolicitudCrearCategoria {
                nombre: "Mascotas".to_string(),
                tipo: "gasto".to_string(),
                padre_id: None,
            },
        )
        .unwrap();
        assert!(
            listar(&servicios, false)
                .unwrap()
                .iter()
                .any(|c| c.id == creada.id)
        );

        let repetida = crear(
            &servicios,
            SolicitudCrearCategoria {
                nombre: "mascotas".to_string(),
                tipo: "gasto".to_string(),
                padre_id: None,
            },
        )
        .unwrap_err();
        assert_eq!(repetida.campo, "nombre");

        let repetida_otro_tipo = crear(
            &servicios,
            SolicitudCrearCategoria {
                nombre: "Mascotas".to_string(),
                tipo: "ingreso".to_string(),
                padre_id: None,
            },
        )
        .unwrap_err();
        assert_eq!(repetida_otro_tipo.campo, "nombre");
    }

    fn cuenta_en(servicios: &Servicios, nombre: &str, moneda: &str, saldo: &str) -> String {
        crear_cuenta(
            servicios,
            SolicitudCrearCuenta {
                nombre: nombre.to_string(),
                tipo: "efectivo".to_string(),
                moneda: moneda.to_string(),
                saldo_inicial: saldo.to_string(),
            },
        )
        .unwrap()
        .id
    }

    /// Lo que la interfaz muestra: "Mis cuentas" y el detalle de cada cuenta.
    fn lo_que_ve_el_usuario(servicios: &Servicios, cuentas: &[&str]) -> serde_json::Value {
        let detalles: Vec<_> = cuentas
            .iter()
            .map(|id| serde_json::to_value(detalle(servicios, id).unwrap()).unwrap())
            .collect();
        serde_json::json!({
            "mis_cuentas": serde_json::to_value(listar_cuentas(servicios).unwrap()).unwrap(),
            "detalles": detalles,
        })
    }

    /// Prueba de autonomía (sección 2.5, paso 5): con la base real en disco y
    /// sin servidor ni red (estos comandos no usan ninguno), se cierra la app
    /// y se reabre; movimientos, marcas de corregido y saldos son idénticos.
    #[test]
    fn prueba_de_autonomia_cerrar_y_reabrir_conserva_todo() {
        let id_unico = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directorio = std::env::temp_dir().join(format!("cuentas-claras-autonomia-{id_unico}"));

        // Primera sesión: el flujo de la entrega en dos monedas.
        let (usd, ves, antes) = {
            let servicios = Servicios::abrir(&directorio).unwrap();
            let usd = cuenta_en(&servicios, "Billetera dólares", "USD", "1000");
            let ves = cuenta_en(&servicios, "Cartera bolívares", "VES", "300");

            // Ejemplo de la sección 2.2.
            registrar(
                &servicios,
                movimiento(&usd, "ingreso", "cat-salario", "800", "2026-01-10"),
            )
            .unwrap();
            let gasto = registrar(
                &servicios,
                movimiento(&usd, "gasto", "cat-alimentacion", "500", "2026-01-11"),
            )
            .unwrap();
            corregir(
                &servicios,
                SolicitudCorregirMovimiento {
                    movimiento_id: gasto.id.clone(),
                    monto_correcto: "50".to_string(),
                },
            )
            .unwrap();

            // Un gasto en otra moneda que deja el saldo en negativo.
            let negativo = registrar(
                &servicios,
                movimiento(&ves, "gasto", "cat-transporte", "350.50", "2026-01-12"),
            )
            .unwrap();
            assert!(negativo.saldo_negativo);

            let antes = lo_que_ve_el_usuario(&servicios, &[&usd, &ves]);
            assert_eq!(antes["detalles"][0]["saldo_actual"], "1750.00");
            assert_eq!(antes["detalles"][1]["saldo_actual"], "-50.50");
            (usd, ves, antes)
            // Al salir del bloque se cierra la base, como al cerrar la app.
        };

        // Segunda sesión: se reabre la misma carpeta de datos.
        let servicios = Servicios::abrir(&directorio).unwrap();
        let despues = lo_que_ve_el_usuario(&servicios, &[&usd, &ves]);
        drop(servicios);
        std::fs::remove_dir_all(&directorio).ok();

        assert_eq!(despues, antes, "tras reabrir, todo debe ser idéntico");
        let historial = despues["detalles"][0]["movimientos"].as_array().unwrap();
        assert!(historial.iter().any(|m| m["corregido"] == true));
        assert!(
            historial
                .iter()
                .any(|m| m["es_ajuste"] == true && m["monto"] == "+450.00")
        );
    }

    #[test]
    fn subcategoria_hereda_el_tipo_del_padre() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![
            "cat-mercado".to_string(),
            "evento-mercado".to_string(),
        ]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let categoria = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo)
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Mercado".to_string(),
                tipo: String::new(),
                padre_id: Some("cat-alimentacion".to_string()),
            })
            .unwrap();

        assert_eq!(categoria.padre_id(), Some("cat-alimentacion"));
        assert_eq!(categoria.tipo(), dominio::libro::TipoMovimiento::Gasto);

        let eventos = almacen.listar().unwrap();

        let DatosEvento::CategoriaCreada(datos) = &eventos[0].datos else {
            panic!("Se esperaba CategoriaCreada");
        };

        assert_eq!(datos.padre_id.as_deref(), Some("cat-alimentacion"));
    }

    #[test]
    fn rechaza_crear_un_tercer_nivel() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![
            "cat-mercado".to_string(),
            "evento-mercado".to_string(),
        ]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

        caso.ejecutar(SolicitudCrearCategoria {
            nombre: "Mercado".to_string(),
            tipo: String::new(),
            padre_id: Some("cat-alimentacion".to_string()),
        })
        .unwrap();

        let error = caso
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Frutas".to_string(),
                tipo: String::new(),
                padre_id: Some("cat-mercado".to_string()),
            })
            .unwrap_err();

        assert!(matches!(error, ErrorCrearCategoria::TercerNivel));
    }

    #[test]
    fn rechaza_subcategoria_de_tipo_distinto_al_padre() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let error = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo)
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Mercado".to_string(),
                tipo: "ingreso".to_string(),
                padre_id: Some("cat-alimentacion".to_string()),
            })
            .unwrap_err();

        assert!(matches!(error, ErrorCrearCategoria::TipoDistintoAlPadre));
    }

    #[test]
    fn permite_mismo_nombre_en_padres_distintos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![
            "cat-cafe-1".to_string(),
            "evento-cafe-1".to_string(),
            "cat-cafe-2".to_string(),
            "evento-cafe-2".to_string(),
        ]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let mut caso = CrearCategoria::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

        caso.ejecutar(SolicitudCrearCategoria {
            nombre: "Café".to_string(),
            tipo: String::new(),
            padre_id: Some("cat-alimentacion".to_string()),
        })
        .unwrap();

        let repetida = caso.ejecutar(SolicitudCrearCategoria {
            nombre: "CAFE".to_string(),
            tipo: String::new(),
            padre_id: Some("cat-alimentacion".to_string()),
        });

        assert!(matches!(
            repetida,
            Err(ErrorCrearCategoria::NombreRepetido { .. })
        ));

        // El mismo nombre bajo otro padre sí está permitido.
        let otra = caso
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Cafe".to_string(),
                tipo: String::new(),
                padre_id: Some("cat-transporte".to_string()),
            })
            .unwrap();

        assert_eq!(otra.padre_id(), Some("cat-transporte"));
    }
}
