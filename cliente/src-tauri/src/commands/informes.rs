//! Comandos de la Entrega 10: los tres informes y la versión de la app.
//!
//! Son finos: toman los parámetros, llaman al cálculo del núcleo y pasan el
//! resultado al formato del contrato. Montos como texto. Sin datos en el
//! rango, lista vacía. Si falta una tasa, la fila lleva `faltante` y ningún
//! total.

use aplicacion::casos_uso::{
    ComposicionInformePatrimonio, ConsultarPatrimonio, InformePatrimonio, MesInformePatrimonio,
    TasaFaltantePatrimonio, TasaFaltantePresupuestaria,
};
use serde::Serialize;
use tauri::State;

use super::cuentas::ErrorCampoDto;
use super::presupuestos::{GastoCategoriaDto, gasto_en_rango};
use crate::composicion::Servicios;

/// El par que no se pudo convertir y la fecha en la que hacía falta la tasa.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FaltanteDto {
    pub origen: String,
    pub destino: String,
    pub hasta_fecha: String,
}

#[derive(Debug, Serialize)]
pub struct ComposicionDto {
    pub cuenta: String,
    pub moneda: String,
    pub saldo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valor_base: Option<String>,
}

/// Un mes con faltante lleva solo `{ mes, faltante }`.
#[derive(Debug, Serialize)]
pub struct MesPatrimonioDto {
    pub mes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faltante: Option<FaltanteDto>,
}

#[derive(Debug, Serialize)]
pub struct InformePatrimonioDto {
    pub moneda_base: String,
    pub composicion: Vec<ComposicionDto>,
    pub evolucion: Vec<MesPatrimonioDto>,
}

/// Una fila de `informe_gasto_categoria`. Las principales traen sus
/// subcategorías y su `total` ya las incluye.
#[derive(Debug, Serialize, PartialEq)]
pub struct GastoCategoriaInformeDto {
    pub categoria_id: String,
    pub categoria: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limite: Option<String>,
    /// "en_orden" | "cerca" | "excedido" | "sin_calcular". Solo con límite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estado: Option<String>,
    pub subcategorias: Vec<GastoCategoriaInformeDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faltante: Option<FaltanteDto>,
}

#[derive(Debug, Serialize)]
pub struct MesEvolucionDto {
    pub mes: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ingresos: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gastos: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub neto: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faltante: Option<FaltanteDto>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct VersionAppDto {
    /// La de tauri.conf.json, la misma que lleva el instalador.
    pub version: String,
    /// "windows" | "linux" | "android" | "macos".
    pub plataforma: String,
    /// A qué servidor habla esta compilación. No está en el contrato; lo usa
    /// la pantalla "Acerca de".
    pub servidor: String,
}

/// `invoke('informe_patrimonio', { desde, hasta, cuenta_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn informe_patrimonio(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
) -> Result<InformePatrimonioDto, ErrorCampoDto> {
    const NO_SE_PUDO_CALCULAR: &str =
        "No se pudo calcular el informe de patrimonio. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|error| ErrorCampoDto::general(error, NO_SE_PUDO_CALCULAR))?;
    let informe = ConsultarPatrimonio::nuevo(&*almacen, &servicios.reloj)
        .ejecutar_rango(&desde, &hasta, cuenta_id.as_deref())
        .map_err(|error| match error.campo() {
            Some("desde") => ErrorCampoDto {
                campo: "desde".to_string(),
                mensaje: "El rango de fechas no es válido.".to_string(),
            },
            Some("cuenta_id") => ErrorCampoDto {
                campo: "cuenta_id".to_string(),
                mensaje: "La cuenta seleccionada no existe.".to_string(),
            },
            Some("fecha") => ErrorCampoDto {
                campo: "hasta".to_string(),
                mensaje: format!("«{hasta}» no es una fecha válida o es futura."),
            },
            _ => ErrorCampoDto::general(error, NO_SE_PUDO_CALCULAR),
        })?;

    Ok(informe_patrimonio_dto(informe))
}

/// `invoke('informe_gasto_categoria', { desde, hasta, cuenta_id?, categoria_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn informe_gasto_categoria(
    servicios: State<'_, Servicios>,
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
    categoria_id: Option<String>,
) -> Result<Vec<GastoCategoriaInformeDto>, ErrorCampoDto> {
    let filas = gasto_en_rango(&servicios, &desde, &hasta, cuenta_id.as_deref())?;
    Ok(filtrar_categoria(
        filas.into_iter().map(gasto_informe).collect(),
        categoria_id.as_deref(),
    ))
}

/// `invoke('informe_evolucion_mensual', { desde, hasta, cuenta_id? })`.
#[tauri::command(rename_all = "snake_case")]
pub fn informe_evolucion_mensual(
    desde: String,
    hasta: String,
    cuenta_id: Option<String>,
) -> Result<Vec<MesEvolucionDto>, ErrorCampoDto> {
    let _ = (desde, hasta, cuenta_id);
    // Falta el cálculo de ingresos, gastos y neto por mes en el núcleo (Jose).
    Err(pendiente())
}

/// `invoke('version_app')`.
#[tauri::command]
pub fn version_app(app: tauri::AppHandle) -> VersionAppDto {
    VersionAppDto {
        version: app.package_info().version.to_string(),
        plataforma: std::env::consts::OS.to_string(),
        servidor: crate::servidor_url::url_servidor(),
    }
}

fn pendiente() -> ErrorCampoDto {
    ErrorCampoDto {
        campo: "general".to_string(),
        mensaje: "Este informe todavía no está disponible.".to_string(),
    }
}

fn informe_patrimonio_dto(informe: InformePatrimonio) -> InformePatrimonioDto {
    InformePatrimonioDto {
        moneda_base: informe.moneda_base,
        composicion: informe
            .composicion
            .into_iter()
            .map(composicion_dto)
            .collect(),
        evolucion: informe
            .evolucion
            .into_iter()
            .map(mes_patrimonio_dto)
            .collect(),
    }
}

fn composicion_dto(composicion: ComposicionInformePatrimonio) -> ComposicionDto {
    ComposicionDto {
        cuenta: composicion.cuenta,
        moneda: composicion.moneda,
        saldo: composicion.saldo,
        valor_base: composicion.valor_base,
    }
}

fn mes_patrimonio_dto(mes: MesInformePatrimonio) -> MesPatrimonioDto {
    MesPatrimonioDto {
        mes: mes.mes,
        total: mes.total,
        faltante: mes.faltante.map(faltante_patrimonio_dto),
    }
}

fn faltante_patrimonio_dto(tasa: TasaFaltantePatrimonio) -> FaltanteDto {
    FaltanteDto {
        origen: tasa.origen,
        destino: tasa.destino,
        hasta_fecha: tasa.hasta_fecha,
    }
}

fn faltante_dto(tasa: TasaFaltantePresupuestaria) -> FaltanteDto {
    FaltanteDto {
        origen: tasa.origen,
        destino: tasa.destino,
        hasta_fecha: tasa.fecha,
    }
}

/// Con faltante no hay total, aunque el cálculo haya dado uno.
fn gasto_informe(fila: GastoCategoriaDto) -> GastoCategoriaInformeDto {
    let faltante = fila.faltante.map(faltante_dto);
    GastoCategoriaInformeDto {
        total: if faltante.is_some() { None } else { fila.total },
        estado: fila.limite.as_ref().and(fila.estado),
        limite: fila.limite,
        categoria_id: fila.categoria_id,
        categoria: fila.categoria,
        subcategorias: fila.subcategorias.into_iter().map(gasto_informe).collect(),
        faltante,
    }
}

/// Sin `categoria_id`, todas. Con una principal, esa con sus subcategorías;
/// con una subcategoría, solo esa fila.
fn filtrar_categoria(
    filas: Vec<GastoCategoriaInformeDto>,
    categoria_id: Option<&str>,
) -> Vec<GastoCategoriaInformeDto> {
    let Some(id) = categoria_id.map(str::trim).filter(|id| !id.is_empty()) else {
        return filas;
    };
    for fila in filas {
        if fila.categoria_id == id {
            return vec![fila];
        }
        if let Some(sub) = fila
            .subcategorias
            .into_iter()
            .find(|s| s.categoria_id == id)
        {
            return vec![sub];
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fila(id: &str, subcategorias: Vec<GastoCategoriaInformeDto>) -> GastoCategoriaInformeDto {
        GastoCategoriaInformeDto {
            categoria_id: id.to_string(),
            categoria: id.to_string(),
            total: Some("1.00".to_string()),
            limite: None,
            estado: None,
            subcategorias,
            faltante: None,
        }
    }

    #[test]
    fn filtra_por_principal_o_por_subcategoria() {
        let filas = || vec![fila("a", vec![fila("a1", vec![])]), fila("b", vec![])];
        assert_eq!(filtrar_categoria(filas(), None).len(), 2);
        assert_eq!(filtrar_categoria(filas(), Some("")).len(), 2);
        let a = filtrar_categoria(filas(), Some("a"));
        assert_eq!(a[0].subcategorias.len(), 1);
        assert_eq!(
            filtrar_categoria(filas(), Some("a1")),
            vec![fila("a1", vec![])]
        );
        assert!(filtrar_categoria(filas(), Some("x")).is_empty());
    }

    #[test]
    fn con_tasa_faltante_no_hay_total() {
        let dto = GastoCategoriaDto {
            categoria_id: "c".to_string(),
            categoria: "Comida".to_string(),
            total: Some("10.00".to_string()),
            moneda: "VES".to_string(),
            archivada: false,
            tasa_faltante: Some("EUR → VES del 2026-03-10".to_string()),
            faltante: Some(TasaFaltantePresupuestaria {
                movimiento_id: "m".to_string(),
                origen: "EUR".to_string(),
                destino: "VES".to_string(),
                fecha: "2026-03-10".to_string(),
            }),
            limite: None,
            estado: Some("sin_calcular".to_string()),
            subcategorias: Vec::new(),
        };
        let informe = gasto_informe(dto);
        assert_eq!(informe.total, None);
        assert_eq!(informe.estado, None);
        let json = serde_json::to_value(&informe).unwrap();
        assert!(json.get("total").is_none());
        assert_eq!(
            json["faltante"],
            serde_json::json!({ "origen": "EUR", "destino": "VES", "hasta_fecha": "2026-03-10" })
        );
    }

    #[test]
    fn sin_gastos_en_el_rango_es_lista_vacia() {
        let servicios = Servicios::en_memoria();
        let filas = gasto_en_rango(&servicios, "2020-01-01", "2020-12-31", None).unwrap();
        assert!(filas.is_empty());
    }

    #[test]
    fn patrimonio_dto_conserva_composicion_y_meses_con_tasa_faltante() {
        let dto = informe_patrimonio_dto(InformePatrimonio {
            moneda_base: "USD".to_string(),
            composicion: vec![ComposicionInformePatrimonio {
                cuenta: "Ahorros".to_string(),
                moneda: "EUR".to_string(),
                saldo: "10.00".to_string(),
                valor_base: None,
            }],
            evolucion: vec![
                MesInformePatrimonio {
                    mes: "2026-01".to_string(),
                    total: None,
                    faltante: Some(TasaFaltantePatrimonio {
                        origen: "EUR".to_string(),
                        destino: "USD".to_string(),
                        hasta_fecha: "2026-01-31".to_string(),
                    }),
                },
                MesInformePatrimonio {
                    mes: "2026-02".to_string(),
                    total: Some("12.00".to_string()),
                    faltante: None,
                },
            ],
        });

        let json = serde_json::to_value(dto).unwrap();
        assert_eq!(json["moneda_base"], "USD");
        assert_eq!(json["composicion"][0]["saldo"], "10.00");
        assert!(json["composicion"][0].get("valor_base").is_none());
        assert!(json["evolucion"][0].get("total").is_none());
        assert_eq!(
            json["evolucion"][0]["faltante"],
            serde_json::json!({
                "origen": "EUR",
                "destino": "USD",
                "hasta_fecha": "2026-01-31"
            })
        );
        assert_eq!(json["evolucion"][1]["total"], "12.00");
        assert!(json["evolucion"][1].get("faltante").is_none());
    }
}
