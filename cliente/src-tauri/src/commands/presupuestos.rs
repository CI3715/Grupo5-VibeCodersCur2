use std::str::FromStr;

use aplicacion::casos_uso::{
    AvancePresupuesto, ConsultarAvancePresupuestario, DefinirPresupuesto, ErrorDefinirPresupuesto,
    ErrorQuitarPresupuesto, GastoPorCategoria, InformeAvancePresupuestario, ListarCategorias,
    QuitarPresupuesto, SolicitudDefinirPresupuesto, SubtotalGasto, TasaFaltantePresupuestaria,
};
use aplicacion::puertos::AlmacenEventos;
use dominio::libro::{AvisoPresupuesto, EstadoPresupuesto, aviso_por_cruce_presupuestario};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Serialize;
use serde_json::Value;
use tauri::State;

use super::cuentas::ErrorCampoDto;
use crate::composicion::Servicios;

#[derive(Debug, Serialize)]
pub struct SubtotalGastoDto {
    pub moneda: String,
    pub total: String,
}

#[derive(Debug, Serialize)]
pub struct TasaFaltantePresupuestariaDto {
    pub movimiento_id: String,
    pub origen: String,
    pub destino: String,
    pub fecha: String,
}

#[derive(Debug, Serialize)]
pub struct GastoPorCategoriaDto {
    pub categoria_id: String,
    pub categoria: String,
    pub padre_id: Option<String>,
    pub moneda_base: String,
    pub total_en_moneda_base: Option<String>,
    pub subtotales_por_moneda: Vec<SubtotalGastoDto>,
    pub tasas_faltantes: Vec<TasaFaltantePresupuestariaDto>,
}

#[derive(Debug, Serialize)]
pub struct AvancePresupuestoDto {
    pub categoria_id: String,
    pub categoria: String,
    pub limite: String,
    pub moneda: String,
    pub umbral: String,
    pub gastado: Option<String>,
    pub porcentaje: Option<String>,
    pub excedido: Option<String>,
    pub estado: Option<String>,
    pub aviso: Option<String>,
    pub tasas_faltantes: Vec<TasaFaltantePresupuestariaDto>,
}

#[derive(Debug, Serialize)]
pub struct InformeAvancePresupuestarioDto {
    pub mes: String,
    pub moneda_base: String,
    pub gastos_por_categoria: Vec<GastoPorCategoriaDto>,
    pub presupuestos: Vec<AvancePresupuestoDto>,
}

/// Consulta el avance mensual y el informe por categoría.
///
/// `cuenta_id` es opcional; si se omite, se incluyen todas las cuentas.
#[tauri::command(rename_all = "snake_case")]
pub fn consultar_avance_presupuestario(
    servicios: State<'_, Servicios>,
    mes: String,
    cuenta_id: Option<String>,
) -> Result<InformeAvancePresupuestarioDto, ErrorCampoDto> {
    const NO_SE_PUDO_CALCULAR: &str =
        "No se pudo calcular el avance presupuestario. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|error| ErrorCampoDto::general(error, NO_SE_PUDO_CALCULAR))?;
    let resultado = ConsultarAvancePresupuestario::nuevo(&*almacen)
        .ejecutar(&mes, cuenta_id.as_deref())
        .map_err(|error| match error.campo() {
            Some("mes") => ErrorCampoDto {
                campo: "mes".to_string(),
                mensaje: format!("«{mes}» no es un mes válido. Usa AAAA-MM."),
            },
            Some("cuenta_id") => ErrorCampoDto {
                campo: "cuenta_id".to_string(),
                mensaje: "La cuenta seleccionada no existe.".to_string(),
            },
            _ => ErrorCampoDto::general(error, NO_SE_PUDO_CALCULAR),
        })?;

    Ok(informe_dto(resultado))
}

fn informe_dto(informe: InformeAvancePresupuestario) -> InformeAvancePresupuestarioDto {
    InformeAvancePresupuestarioDto {
        mes: informe.mes,
        moneda_base: informe.moneda_base,
        gastos_por_categoria: informe
            .gastos_por_categoria
            .into_iter()
            .map(gasto_categoria_dto)
            .collect(),
        presupuestos: informe
            .presupuestos
            .into_iter()
            .map(avance_presupuesto_dto)
            .collect(),
    }
}

fn gasto_categoria_dto(gasto: GastoPorCategoria) -> GastoPorCategoriaDto {
    GastoPorCategoriaDto {
        categoria_id: gasto.categoria_id,
        categoria: gasto.categoria,
        padre_id: gasto.padre_id,
        moneda_base: gasto.moneda_base,
        total_en_moneda_base: gasto.total_en_moneda_base,
        subtotales_por_moneda: gasto
            .subtotales_por_moneda
            .into_iter()
            .map(subtotal_dto)
            .collect(),
        tasas_faltantes: gasto
            .tasas_faltantes
            .into_iter()
            .map(tasa_faltante_dto)
            .collect(),
    }
}

fn avance_presupuesto_dto(avance: AvancePresupuesto) -> AvancePresupuestoDto {
    AvancePresupuestoDto {
        categoria_id: avance.categoria_id,
        categoria: avance.categoria,
        limite: avance.limite,
        moneda: avance.moneda,
        umbral: avance.umbral,
        gastado: avance.gastado,
        porcentaje: avance.porcentaje,
        excedido: avance.excedido,
        estado: avance.estado.map(estado_codigo),
        aviso: avance.aviso.map(aviso_codigo),
        tasas_faltantes: avance
            .tasas_faltantes
            .into_iter()
            .map(tasa_faltante_dto)
            .collect(),
    }
}

fn subtotal_dto(subtotal: SubtotalGasto) -> SubtotalGastoDto {
    SubtotalGastoDto {
        moneda: subtotal.moneda,
        total: subtotal.total,
    }
}

fn tasa_faltante_dto(tasa: TasaFaltantePresupuestaria) -> TasaFaltantePresupuestariaDto {
    TasaFaltantePresupuestariaDto {
        movimiento_id: tasa.movimiento_id,
        origen: tasa.origen,
        destino: tasa.destino,
        fecha: tasa.fecha,
    }
}

fn estado_codigo(estado: EstadoPresupuesto) -> String {
    match estado {
        EstadoPresupuesto::EnOrden => "en_orden",
        EstadoPresupuesto::CercaDelLimite => "cerca_del_limite",
        EstadoPresupuesto::Excedido => "excedido",
    }
    .to_string()
}

fn aviso_codigo(aviso: AvisoPresupuesto) -> String {
    match aviso {
        AvisoPresupuesto::Ninguno => "ninguno",
        AvisoPresupuesto::CercaDelLimite => "cerca_del_limite",
        AvisoPresupuesto::Excedido => "excedido",
    }
    .to_string()
}

// --- Contrato de la Entrega 9 ---------------------------------------------
//
// `listar_presupuestos`, `gasto_por_categoria`, `definir_presupuesto` y
// `quitar_presupuesto` traducen el informe de Jose al contrato que usa la
// interfaz. Los montos se suman exactos en el caso de uso y aquí se
// redondean una sola vez, a 2 decimales, para mostrarlos.

/// Una fila de `listar_presupuestos(mes)`.
#[derive(Debug, Serialize)]
pub struct PresupuestoDto {
    pub categoria_id: String,
    pub categoria: String,
    pub limite: String,
    pub moneda: String,
    /// Porcentaje entero, de 1 a 99.
    pub umbral: u32,
    /// `null` si falta una tasa.
    pub gastado: Option<String>,
    /// Entero ya redondeado; `null` si falta una tasa.
    pub porcentaje: Option<i64>,
    /// "en_orden" | "cerca" | "excedido" | "sin_calcular".
    pub estado: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excedido: Option<String>,
    /// La tasa que falta, por ejemplo "USD → VES del 2026-11-10".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasa_faltante: Option<String>,
}

/// Una fila de `gasto_por_categoria`. Las principales traen sus
/// subcategorías; su `total` ya las incluye.
#[derive(Debug, Serialize)]
pub struct GastoCategoriaDto {
    pub categoria_id: String,
    pub categoria: String,
    /// En moneda base; `null` si falta una tasa.
    pub total: Option<String>,
    pub moneda: String,
    pub archivada: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasa_faltante: Option<String>,
    /// La misma tasa, sin formatear, para `informe_gasto_categoria`. No
    /// viaja en `gasto_por_categoria`.
    #[serde(skip)]
    pub faltante: Option<TasaFaltantePresupuestaria>,
    /// Solo si el rango cae dentro de un mes con presupuesto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estado: Option<String>,
    pub subcategorias: Vec<GastoCategoriaDto>,
}

/// Aviso de `registrar_movimiento`: el gasto cruzó el umbral o el límite.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AvisoDto {
    pub categoria_id: String,
    pub categoria: String,
    /// "cerca" o "excedido". Si cruzó los dos a la vez, solo "excedido".
    pub tipo: String,
    pub gastado: String,
    pub limite: String,
    pub moneda: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excedido: Option<String>,
}

/// `invoke('listar_presupuestos', { mes })` con mes "AAAA-MM".
#[tauri::command(rename_all = "snake_case")]
pub fn listar_presupuestos(
    servicios: State<'_, Servicios>,
    mes: String,
) -> Result<Vec<PresupuestoDto>, ErrorCampoDto> {
    listar(&servicios, &mes)
}

/// `invoke('gasto_por_categoria', { desde, hasta, cuenta_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn gasto_por_categoria(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
) -> Result<Vec<GastoCategoriaDto>, ErrorCampoDto> {
    gasto_en_rango(&servicios, &desde, &hasta, cuenta_id.as_deref())
}

/// `invoke('definir_presupuesto', { categoria_id, limite, umbral })`. El
/// límite va en la moneda base y rige desde el mes actual; los meses
/// anteriores conservan el suyo.
#[tauri::command(rename_all = "snake_case")]
pub fn definir_presupuesto(
    servicios: State<'_, Servicios>,
    categoria_id: String,
    limite: String,
    umbral: Option<Value>,
) -> Result<(), ErrorCampoDto> {
    definir(&servicios, categoria_id, limite, umbral)
}

/// `invoke('quitar_presupuesto', { categoria_id })`. Desde el mes actual.
#[tauri::command(rename_all = "snake_case")]
pub fn quitar_presupuesto(
    servicios: State<'_, Servicios>,
    categoria_id: String,
) -> Result<(), ErrorCampoDto> {
    quitar(&servicios, &categoria_id)
}

pub(crate) fn listar(
    servicios: &Servicios,
    mes: &str,
) -> Result<Vec<PresupuestoDto>, ErrorCampoDto> {
    const NO_SE_PUDO: &str = "No se pudieron cargar los presupuestos. Intenta de nuevo.";
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    let informe = ConsultarAvancePresupuestario::nuevo(&*almacen)
        .ejecutar(mes, None)
        .map_err(|e| match e.campo() {
            Some("mes") => ErrorCampoDto {
                campo: "mes".to_string(),
                mensaje: format!("«{mes}» no es un mes válido. Usa AAAA-MM."),
            },
            _ => ErrorCampoDto::general(e, NO_SE_PUDO),
        })?;

    Ok(informe
        .presupuestos
        .into_iter()
        .map(presupuesto_dto)
        .collect())
}

fn presupuesto_dto(avance: AvancePresupuesto) -> PresupuestoDto {
    PresupuestoDto {
        excedido: (avance.estado == Some(EstadoPresupuesto::Excedido))
            .then(|| avance.excedido.as_deref().map(para_mostrar))
            .flatten(),
        tasa_faltante: avance.tasas_faltantes.first().map(nombrar_tasa),
        estado: estado_contrato(avance.estado),
        limite: para_mostrar(&avance.limite),
        umbral: umbral_entero(&avance.umbral),
        gastado: avance.gastado.as_deref().map(para_mostrar),
        porcentaje: avance
            .porcentaje
            .as_deref()
            .and_then(|p| Decimal::from_str(p).ok())
            .and_then(|p| {
                p.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
                    .try_into()
                    .ok()
            }),
        categoria_id: avance.categoria_id,
        categoria: avance.categoria,
        moneda: avance.moneda,
    }
}

pub(crate) fn gasto_en_rango(
    servicios: &Servicios,
    desde: &str,
    hasta: &str,
    cuenta_id: Option<&str>,
) -> Result<Vec<GastoCategoriaDto>, ErrorCampoDto> {
    const NO_SE_PUDO: &str = "No se pudo calcular el gasto por categoría. Intenta de nuevo.";
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    let informe = ConsultarAvancePresupuestario::nuevo(&*almacen)
        .ejecutar_rango(desde.trim(), hasta.trim(), cuenta_id)
        .map_err(|e| match e.campo() {
            Some("desde") => ErrorCampoDto {
                campo: "desde".to_string(),
                mensaje:
                    "Elige un rango válido: la fecha inicial no puede ser posterior a la final."
                        .to_string(),
            },
            Some("cuenta_id") => ErrorCampoDto {
                campo: "cuenta_id".to_string(),
                mensaje: "La cuenta seleccionada no existe.".to_string(),
            },
            _ => ErrorCampoDto::general(e, NO_SE_PUDO),
        })?;
    // Una eliminada que quedó referenciada también sale como archivada.
    let archivadas: Vec<String> = ListarCategorias::nuevo(&*almacen)
        .ejecutar_con_archivadas(true)
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?
        .into_iter()
        .filter(|c| c.archivada)
        .map(|c| c.id)
        .collect();

    let fila = |gasto: &GastoPorCategoria| {
        let presupuesto = informe
            .presupuestos
            .iter()
            .find(|p| p.categoria_id == gasto.categoria_id);
        GastoCategoriaDto {
            categoria_id: gasto.categoria_id.clone(),
            categoria: gasto.categoria.clone(),
            total: gasto.total_en_moneda_base.as_deref().map(para_mostrar),
            moneda: gasto.moneda_base.clone(),
            archivada: archivadas.contains(&gasto.categoria_id),
            tasa_faltante: gasto.tasas_faltantes.first().map(nombrar_tasa),
            faltante: gasto.tasas_faltantes.first().cloned(),
            limite: presupuesto.map(|p| para_mostrar(&p.limite)),
            estado: presupuesto.map(|p| estado_contrato(p.estado)),
            subcategorias: Vec::new(),
        }
    };

    let mut principales: Vec<GastoCategoriaDto> = informe
        .gastos_por_categoria
        .iter()
        .filter(|g| g.padre_id.is_none())
        .map(fila)
        .collect();
    for gasto in informe
        .gastos_por_categoria
        .iter()
        .filter(|g| g.padre_id.is_some())
    {
        let padre = gasto.padre_id.as_deref();
        match principales
            .iter_mut()
            .find(|p| Some(p.categoria_id.as_str()) == padre)
        {
            Some(principal) => principal.subcategorias.push(fila(gasto)),
            // El padre siempre suma a sus hijas; si no aparece, mejor
            // mostrarla sola que perderla.
            None => principales.push(fila(gasto)),
        }
    }
    Ok(principales)
}

pub(crate) fn definir(
    servicios: &Servicios,
    categoria_id: String,
    limite: String,
    umbral: Option<Value>,
) -> Result<(), ErrorCampoDto> {
    const NO_SE_PUDO: &str = "No se pudo guardar el presupuesto. Intenta de nuevo.";
    let error_umbral = || ErrorCampoDto {
        campo: "umbral".to_string(),
        mensaje: "El umbral debe ser un número entero entre 1 y 99.".to_string(),
    };
    // La interfaz manda el porcentaje (80); el evento guarda la proporción ("0.80").
    let umbral: Option<u64> = match umbral {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => Some(n.as_u64().ok_or_else(error_umbral)?),
        Some(Value::String(texto)) => Some(texto.trim().parse().map_err(|_| error_umbral())?),
        Some(_) => return Err(error_umbral()),
    };
    if umbral.is_some_and(|u| !(1..=99).contains(&u)) {
        return Err(error_umbral());
    }

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    DefinirPresupuesto::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(SolicitudDefinirPresupuesto {
        categoria_id,
        limite: limite.trim().to_string(),
        umbral: umbral.map(|u| format!("0.{u:02}")),
        desde_mes: None,
    })
    .map(|_| ())
    .map_err(|e| {
        let mensaje = match &e {
            ErrorDefinirPresupuesto::CategoriaNoExiste => "Elige una categoría.",
            ErrorDefinirPresupuesto::CategoriaNoDisponible => {
                "La categoría está archivada; no puede tener presupuesto."
            }
            ErrorDefinirPresupuesto::CategoriaNoEsGasto => {
                "Solo las categorías de gasto pueden tener presupuesto."
            }
            ErrorDefinirPresupuesto::LimiteInvalido => {
                "El límite debe ser un monto mayor que cero, con los decimales de la moneda base."
            }
            ErrorDefinirPresupuesto::UmbralInvalido => {
                "El umbral debe ser un número entero entre 1 y 99."
            }
            ErrorDefinirPresupuesto::MesInvalido | ErrorDefinirPresupuesto::MesPasado => {
                "El presupuesto solo puede regir desde el mes actual."
            }
            ErrorDefinirPresupuesto::MonedaBaseNoExiste | ErrorDefinirPresupuesto::Almacen(_) => {
                return ErrorCampoDto::general(&e, NO_SE_PUDO);
            }
        };
        ErrorCampoDto {
            campo: e.campo().unwrap_or("general").to_string(),
            mensaje: mensaje.to_string(),
        }
    })
}

pub(crate) fn quitar(servicios: &Servicios, categoria_id: &str) -> Result<(), ErrorCampoDto> {
    const NO_SE_PUDO: &str = "No se pudo quitar el presupuesto. Intenta de nuevo.";
    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO))?;
    QuitarPresupuesto::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(categoria_id)
    .map(|_| ())
    .map_err(|e| match e {
        ErrorQuitarPresupuesto::CategoriaNoExiste => ErrorCampoDto {
            campo: "categoria_id".to_string(),
            mensaje: "Esta categoría ya no existe.".to_string(),
        },
        otro => ErrorCampoDto::general(otro, NO_SE_PUDO),
    })
}

/// Avance del mes para decidir avisos. `None` si no se puede calcular: el
/// registro nunca se bloquea por esto.
pub(crate) fn informe_del_mes<A: AlmacenEventos>(
    almacen: &A,
    mes: &str,
) -> Option<InformeAvancePresupuestario> {
    match ConsultarAvancePresupuestario::nuevo(almacen).ejecutar(mes, None) {
        Ok(informe) => Some(informe),
        Err(_) => {
            log::warn!("No se pudo calcular el avance del mes para los avisos.");
            None
        }
    }
}

/// Compara el estado de cada presupuesto antes y después del gasto. Solo
/// avisa si este gasto cruzó el umbral o el límite.
pub(crate) fn avisos_al_registrar(
    antes: &InformeAvancePresupuestario,
    despues: &InformeAvancePresupuestario,
) -> Vec<AvisoDto> {
    despues
        .presupuestos
        .iter()
        .filter_map(|ahora| {
            let previo = antes
                .presupuestos
                .iter()
                .find(|p| p.categoria_id == ahora.categoria_id)?;
            let aviso = aviso_por_cruce_presupuestario(previo.estado?, ahora.estado?);
            let tipo = match aviso {
                AvisoPresupuesto::Ninguno => return None,
                AvisoPresupuesto::CercaDelLimite => "cerca",
                AvisoPresupuesto::Excedido => "excedido",
            };
            Some(AvisoDto {
                categoria_id: ahora.categoria_id.clone(),
                categoria: ahora.categoria.clone(),
                tipo: tipo.to_string(),
                gastado: para_mostrar(ahora.gastado.as_deref()?),
                limite: para_mostrar(&ahora.limite),
                moneda: ahora.moneda.clone(),
                excedido: (aviso == AvisoPresupuesto::Excedido)
                    .then(|| ahora.excedido.as_deref().map(para_mostrar))
                    .flatten(),
            })
        })
        .collect()
}

fn estado_contrato(estado: Option<EstadoPresupuesto>) -> String {
    match estado {
        Some(EstadoPresupuesto::EnOrden) => "en_orden",
        Some(EstadoPresupuesto::CercaDelLimite) => "cerca",
        Some(EstadoPresupuesto::Excedido) => "excedido",
        None => "sin_calcular",
    }
    .to_string()
}

fn nombrar_tasa(tasa: &TasaFaltantePresupuestaria) -> String {
    format!("{} → {} del {}", tasa.origen, tasa.destino, tasa.fecha)
}

/// "0.8" → 80.
fn umbral_entero(proporcion: &str) -> u32 {
    Decimal::from_str(proporcion)
        .ok()
        .and_then(|p| (p * Decimal::ONE_HUNDRED).round().try_into().ok())
        .unwrap_or(0)
}

/// Único redondeo del camino: 2 decimales, mitad hacia arriba.
fn para_mostrar(monto: &str) -> String {
    match Decimal::from_str(monto) {
        Ok(valor) => {
            let mut redondeado =
                valor.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
            redondeado.rescale(2);
            redondeado.to_string()
        }
        Err(_) => monto.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_estados_y_avisos_a_codigos_estables() {
        assert_eq!(
            estado_codigo(EstadoPresupuesto::CercaDelLimite),
            "cerca_del_limite"
        );
        assert_eq!(aviso_codigo(AvisoPresupuesto::Excedido), "excedido");
    }

    use crate::commands::cuentas::crear as crear_cuenta;
    use crate::commands::movimientos::{MovimientoDto, crear as crear_categoria, registrar};
    use aplicacion::casos_uso::{
        SolicitudCrearCategoria, SolicitudCrearCuenta, SolicitudRegistrarMovimiento,
    };
    use aplicacion::puertos::Reloj;
    use infraestructura::RelojSistema;
    use serde_json::json;

    /// Los presupuestos rigen desde el mes actual del reloj real.
    fn mes_actual() -> String {
        RelojSistema.hoy()[..7].to_string()
    }

    fn preparar() -> (Servicios, String, String) {
        let servicios = Servicios::en_memoria();
        let cuenta = crear_cuenta(
            &servicios,
            SolicitudCrearCuenta {
                nombre: "Banco".to_string(),
                tipo: "banco".to_string(),
                moneda: "USD".to_string(),
                saldo_inicial: "100000.00".to_string(),
            },
        )
        .unwrap()
        .id;
        let mercado = crear_categoria(
            &servicios,
            SolicitudCrearCategoria {
                nombre: "Mercado".to_string(),
                tipo: "gasto".to_string(),
                padre_id: Some("cat-alimentacion".to_string()),
            },
        )
        .unwrap()
        .id;
        (servicios, cuenta, mercado)
    }

    fn gasto(servicios: &Servicios, cuenta: &str, categoria: &str, monto: &str) -> MovimientoDto {
        registrar(
            servicios,
            SolicitudRegistrarMovimiento {
                cuenta_id: cuenta.to_string(),
                tipo: "gasto".to_string(),
                monto: monto.to_string(),
                fecha: format!("{}-01", mes_actual()),
                categoria_id: categoria.to_string(),
                nota: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn la_tabla_del_ejemplo_avisa_una_vez_al_cruzar_el_umbral_y_otra_al_exceder() {
        let (servicios, cuenta, mercado) = preparar();
        definir(
            &servicios,
            "cat-alimentacion".to_string(),
            "60000.00".to_string(),
            Some(json!(80)),
        )
        .unwrap();

        // (monto, porcentaje, estado, avisos de este gasto)
        let pasos = [
            ("20000.00", 33, "en_orden", 0),
            ("26610.00", 78, "en_orden", 0),
            ("5000.00", 86, "cerca", 1),
            ("4000.00", 93, "cerca", 0),
            ("5000.00", 101, "excedido", 1),
        ];
        for (monto, porcentaje, estado, avisos) in pasos {
            // La subcategoría suma al presupuesto de la principal.
            let movimiento = gasto(&servicios, &cuenta, &mercado, monto);
            assert_eq!(movimiento.avisos.len(), avisos, "gasto de {monto}");

            let fila = listar(&servicios, &mes_actual()).unwrap().remove(0);
            assert_eq!(fila.porcentaje, Some(porcentaje), "gasto de {monto}");
            assert_eq!(fila.estado, estado);
        }

        let fila = listar(&servicios, &mes_actual()).unwrap().remove(0);
        assert_eq!(
            serde_json::to_value(&fila).unwrap(),
            json!({
                "categoria_id": "cat-alimentacion",
                "categoria": "Alimentación",
                "limite": "60000.00",
                "moneda": "USD",
                "umbral": 80,
                "gastado": "60610.00",
                "porcentaje": 101,
                "estado": "excedido",
                "excedido": "610.00",
            })
        );
    }

    #[test]
    fn cruzar_umbral_y_limite_de_una_vez_muestra_solo_excedido() {
        let (servicios, cuenta, _) = preparar();
        definir(
            &servicios,
            "cat-alimentacion".to_string(),
            "100.00".to_string(),
            None,
        )
        .unwrap();

        let movimiento = gasto(&servicios, &cuenta, "cat-alimentacion", "150.00");
        assert_eq!(
            serde_json::to_value(&movimiento.avisos).unwrap(),
            json!([{
                "categoria_id": "cat-alimentacion",
                "categoria": "Alimentación",
                "tipo": "excedido",
                "gastado": "150.00",
                "limite": "100.00",
                "moneda": "USD",
                "excedido": "50.00",
            }])
        );
    }

    #[test]
    fn el_umbral_se_compara_exacto() {
        let (servicios, cuenta, _) = preparar();
        definir(
            &servicios,
            "cat-alimentacion".to_string(),
            "60000.00".to_string(),
            Some(json!(80)),
        )
        .unwrap();

        let movimiento = gasto(&servicios, &cuenta, "cat-alimentacion", "47999.99");
        assert!(movimiento.avisos.is_empty());
        assert_eq!(
            listar(&servicios, &mes_actual()).unwrap()[0].estado,
            "en_orden"
        );

        let movimiento = gasto(&servicios, &cuenta, "cat-alimentacion", "0.01");
        assert_eq!(movimiento.avisos[0].tipo, "cerca");
        assert!(movimiento.avisos[0].excedido.is_none());
    }

    #[test]
    fn umbral_fuera_de_rango_o_categoria_de_ingreso_fallan_en_su_campo() {
        let (servicios, _, _) = preparar();
        for umbral in [json!(0), json!(100), json!(80.5), json!("abc")] {
            let e = definir(
                &servicios,
                "cat-alimentacion".to_string(),
                "10.00".to_string(),
                Some(umbral),
            )
            .unwrap_err();
            assert_eq!(e.campo, "umbral");
        }
        let e = definir(
            &servicios,
            "cat-salario".to_string(),
            "10.00".to_string(),
            Some(json!(80)),
        )
        .unwrap_err();
        assert_eq!(e.campo, "categoria_id");
        let e = definir(
            &servicios,
            "cat-alimentacion".to_string(),
            "-5".to_string(),
            Some(json!(80)),
        )
        .unwrap_err();
        assert_eq!(e.campo, "limite");
    }

    #[test]
    fn quitar_el_presupuesto_lo_saca_del_mes() {
        let (servicios, _, _) = preparar();
        definir(
            &servicios,
            "cat-alimentacion".to_string(),
            "100.00".to_string(),
            None,
        )
        .unwrap();
        assert_eq!(listar(&servicios, &mes_actual()).unwrap()[0].umbral, 80);
        quitar(&servicios, "cat-alimentacion").unwrap();
        assert!(listar(&servicios, &mes_actual()).unwrap().is_empty());
    }

    #[test]
    fn gasto_por_categoria_agrupa_subcategorias_y_filtra_por_cuenta() {
        let (servicios, cuenta, mercado) = preparar();
        gasto(&servicios, &cuenta, &mercado, "30.00");
        gasto(&servicios, &cuenta, "cat-alimentacion", "20.00");
        gasto(&servicios, &cuenta, "cat-salud", "5.00");

        let mes = mes_actual();
        let filas =
            gasto_en_rango(&servicios, &format!("{mes}-01"), &format!("{mes}-28"), None).unwrap();
        let alimentacion = filas
            .iter()
            .find(|f| f.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(alimentacion.total.as_deref(), Some("50.00"));
        assert_eq!(alimentacion.subcategorias.len(), 1);
        assert_eq!(
            alimentacion.subcategorias[0].total.as_deref(),
            Some("30.00")
        );
        assert!(filas.iter().all(|f| f.categoria_id != mercado));

        let e = gasto_en_rango(&servicios, &format!("{mes}-01"), "2026-01-01", None).unwrap_err();
        assert_eq!(e.campo, "desde");
        let e = gasto_en_rango(
            &servicios,
            &format!("{mes}-01"),
            &format!("{mes}-28"),
            Some("otra"),
        )
        .unwrap_err();
        assert_eq!(e.campo, "cuenta_id");
    }

    #[test]
    fn los_montos_se_redondean_solo_al_mostrar() {
        assert_eq!(para_mostrar("51610"), "51610.00");
        assert_eq!(para_mostrar("10.005"), "10.01");
        assert_eq!(para_mostrar("47999.994"), "47999.99");
        assert_eq!(umbral_entero("0.8"), 80);
        assert_eq!(umbral_entero("0.05"), 5);
    }
}
