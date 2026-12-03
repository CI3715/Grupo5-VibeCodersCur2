use aplicacion::casos_uso::{
    AvancePresupuesto, ConsultarAvancePresupuestario, GastoPorCategoria,
    InformeAvancePresupuestario, SubtotalGasto, TasaFaltantePresupuestaria,
};
use dominio::libro::{AvisoPresupuesto, EstadoPresupuesto};
use serde::Serialize;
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
}
