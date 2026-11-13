//! Comandos Tauri de la Entrega 4: monedas propias, tasas de cambio, moneda
//! base y patrimonio consolidado.
//!
//! Igual que en `cuentas.rs`, cada comando solo toma las piezas de la raíz de
//! composición y llama al caso de uso. Los valores (tasas, saldos, totales)
//! viajan como texto; los errores llegan como `{ campo, mensaje }`, con
//! `campo: "general"` cuando no corresponden a un campo del formulario.

use aplicacion::casos_uso::{
    CambiarMonedaBase, ConsultarPatrimonio, CrearMoneda, EliminarTasa, ErrorCambiarMonedaBase,
    ErrorConsultarPatrimonio, ErrorCrearMoneda, ErrorEliminarTasa, ErrorRegistrarTasa, ListarTasas,
    ObtenerMonedaBase, RegistrarTasa, SolicitudCrearMoneda, SolicitudRegistrarTasa,
};
use serde::Serialize;
use tauri::State;

use super::cuentas::{ErrorCampoDto, MonedaDto};
use crate::composicion::Servicios;

/// Tasa del historial de un par.
#[derive(Debug, Serialize)]
pub struct TasaDto {
    pub id: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
}

/// Tasa recién registrada: además de sus datos, el par al que pertenece.
#[derive(Debug, Serialize)]
pub struct TasaRegistradaDto {
    pub id: String,
    pub par: String,
    pub origen: String,
    pub destino: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
}

/// Historial de un par ("USD→VES"), en el orden en que se registraron.
#[derive(Debug, Serialize)]
pub struct HistorialParDto {
    pub par: String,
    pub historial: Vec<TasaDto>,
}

#[derive(Debug, Serialize)]
pub struct CuentaPatrimonioDto {
    pub nombre: String,
    pub moneda: String,
    pub saldo: String,
}

#[derive(Debug, Serialize)]
pub struct SubtotalPatrimonioDto {
    pub moneda: String,
    pub total: String,
}

/// `inversa: true` indica que se usó la tasa registrada en sentido contrario.
#[derive(Debug, Serialize)]
pub struct TasaUsadaDto {
    pub origen: String,
    pub destino: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
    pub inversa: bool,
}

#[derive(Debug, Serialize)]
pub struct ConsolidadoDto {
    pub total: String,
    pub tasas_usadas: Vec<TasaUsadaDto>,
}

/// Par sin tasa con fecha igual o anterior a `hasta_fecha`.
#[derive(Debug, Serialize)]
pub struct FaltanteDto {
    pub origen: String,
    pub destino: String,
    pub hasta_fecha: String,
}

/// `consolidado` siempre viene: si falta alguna tasa, su total solo suma lo
/// que se pudo convertir (total parcial, pedido por el profesor) y
/// `faltantes` dice qué pares faltan.
#[derive(Debug, Serialize)]
pub struct PatrimonioDto {
    pub moneda_base: String,
    pub cuentas: Vec<CuentaPatrimonioDto>,
    pub subtotales: Vec<SubtotalPatrimonioDto>,
    pub consolidado: Option<ConsolidadoDto>,
    pub faltantes: Vec<FaltanteDto>,
}

#[tauri::command(rename_all = "snake_case")]
pub fn crear_moneda(
    servicios: State<'_, Servicios>,
    codigo: String,
    nombre: String,
    simbolo: String,
    decimales: u32,
) -> Result<MonedaDto, ErrorCampoDto> {
    crear_moneda_en(
        &servicios,
        SolicitudCrearMoneda {
            codigo,
            nombre,
            simbolo,
            decimales,
        },
    )
}

#[tauri::command(rename_all = "snake_case")]
pub fn registrar_tasa(
    servicios: State<'_, Servicios>,
    origen: String,
    destino: String,
    valor: String,
    fecha: String,
    fuente: String,
) -> Result<TasaRegistradaDto, ErrorCampoDto> {
    registrar_tasa_en(
        &servicios,
        SolicitudRegistrarTasa {
            origen,
            destino,
            valor,
            fecha,
            fuente,
        },
    )
}

/// La interfaz envía `invoke('eliminar_tasa', { tasa_id })`.
#[tauri::command(rename_all = "snake_case")]
pub fn eliminar_tasa(
    servicios: State<'_, Servicios>,
    tasa_id: String,
) -> Result<(), ErrorCampoDto> {
    eliminar_tasa_en(&servicios, &tasa_id)
}

#[tauri::command]
pub fn listar_tasas(
    servicios: State<'_, Servicios>,
) -> Result<Vec<HistorialParDto>, ErrorCampoDto> {
    listar_tasas_en(&servicios)
}

#[tauri::command]
pub fn obtener_moneda_base(servicios: State<'_, Servicios>) -> Result<String, ErrorCampoDto> {
    obtener_moneda_base_en(&servicios)
}

#[tauri::command]
pub fn cambiar_moneda_base(
    servicios: State<'_, Servicios>,
    codigo: String,
) -> Result<String, ErrorCampoDto> {
    cambiar_moneda_base_en(&servicios, &codigo)
}

/// `fecha` en formato "AAAA-MM-DD"; hoy o una fecha pasada.
#[tauri::command]
pub fn consultar_patrimonio(
    servicios: State<'_, Servicios>,
    fecha: String,
) -> Result<PatrimonioDto, ErrorCampoDto> {
    consultar_patrimonio_en(&servicios, &fecha)
}

fn crear_moneda_en(
    servicios: &Servicios,
    solicitud: SolicitudCrearMoneda,
) -> Result<MonedaDto, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo guardar la moneda. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;
    let moneda = CrearMoneda::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(solicitud)
    .map_err(|error| match error {
        ErrorCrearMoneda::Validacion(e) => ErrorCampoDto {
            campo: e.campo().to_string(),
            mensaje: e.to_string(),
        },
        ErrorCrearMoneda::Almacen(e) => ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR),
    })?;

    Ok(MonedaDto {
        codigo: moneda.codigo().to_string(),
        nombre: moneda.nombre().to_string(),
        simbolo: moneda.simbolo().to_string(),
        decimales: moneda.decimales(),
        de_fabrica: false,
    })
}

fn registrar_tasa_en(
    servicios: &Servicios,
    solicitud: SolicitudRegistrarTasa,
) -> Result<TasaRegistradaDto, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo guardar la tasa. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;
    let tasa = RegistrarTasa::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(solicitud)
    .map_err(|error| match error {
        ErrorRegistrarTasa::Tasa(e) => ErrorCampoDto {
            campo: e.campo().to_string(),
            mensaje: e.to_string(),
        },
        otro => ErrorCampoDto::general(otro, NO_SE_PUDO_GUARDAR),
    })?;

    // El evento tiene los datos ya normalizados, tal como se guardaron.
    let registro = tasa.evento_registro();
    Ok(TasaRegistradaDto {
        par: format!("{}→{}", registro.origen, registro.destino),
        id: registro.tasa_id,
        origen: registro.origen,
        destino: registro.destino,
        valor: registro.valor,
        fecha: registro.fecha,
        fuente: registro.fuente,
    })
}

fn eliminar_tasa_en(servicios: &Servicios, tasa_id: &str) -> Result<(), ErrorCampoDto> {
    const NO_SE_PUDO_ELIMINAR: &str = "No se pudo eliminar la tasa. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_ELIMINAR))?;
    EliminarTasa::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(tasa_id)
    .map_err(|error| match error {
        ErrorEliminarTasa::TasaNoExiste { .. } => ErrorCampoDto {
            campo: "general".to_string(),
            mensaje: "Esa tasa ya no existe o ya fue eliminada.".to_string(),
        },
        ErrorEliminarTasa::Almacen(e) => ErrorCampoDto::general(e, NO_SE_PUDO_ELIMINAR),
    })
}

fn listar_tasas_en(servicios: &Servicios) -> Result<Vec<HistorialParDto>, ErrorCampoDto> {
    const NO_SE_PUDO_LEER: &str = "No se pudieron cargar las tasas. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    let pares = ListarTasas::nuevo(&*almacen)
        .ejecutar()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;

    Ok(pares
        .into_iter()
        .map(|par| HistorialParDto {
            par: par.par,
            historial: par
                .historial
                .into_iter()
                .map(|t| TasaDto {
                    id: t.id,
                    valor: t.valor,
                    fecha: t.fecha,
                    fuente: t.fuente,
                })
                .collect(),
        })
        .collect())
}

fn obtener_moneda_base_en(servicios: &Servicios) -> Result<String, ErrorCampoDto> {
    const NO_SE_PUDO_LEER: &str = "No se pudo cargar la moneda base. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    ObtenerMonedaBase::nuevo(&*almacen)
        .ejecutar()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))
}

fn cambiar_moneda_base_en(servicios: &Servicios, codigo: &str) -> Result<String, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo cambiar la moneda base. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;
    CambiarMonedaBase::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(codigo)
    .map_err(|error| match error {
        ErrorCambiarMonedaBase::MonedaNoExiste { codigo } => ErrorCampoDto {
            campo: "codigo".to_string(),
            mensaje: format!("La moneda «{codigo}» no está en el catálogo."),
        },
        ErrorCambiarMonedaBase::Almacen(e) => ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR),
    })
}

fn consultar_patrimonio_en(
    servicios: &Servicios,
    fecha: &str,
) -> Result<PatrimonioDto, ErrorCampoDto> {
    const NO_SE_PUDO_CALCULAR: &str = "No se pudo calcular el patrimonio. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_CALCULAR))?;
    let resultado = ConsultarPatrimonio::nuevo(&*almacen, &servicios.reloj)
        .ejecutar(fecha)
        .map_err(|error| match error {
            ErrorConsultarPatrimonio::FechaConsulta(_) => ErrorCampoDto {
                campo: "fecha".to_string(),
                mensaje: format!("«{fecha}» no es una fecha válida."),
            },
            ErrorConsultarPatrimonio::FechaFutura => ErrorCampoDto {
                campo: "fecha".to_string(),
                mensaje: "La fecha no puede ser posterior a hoy.".to_string(),
            },
            otro => ErrorCampoDto::general(otro, NO_SE_PUDO_CALCULAR),
        })?;

    Ok(PatrimonioDto {
        moneda_base: resultado.moneda_base,
        cuentas: resultado
            .cuentas
            .into_iter()
            .map(|c| CuentaPatrimonioDto {
                nombre: c.nombre,
                moneda: c.moneda,
                saldo: c.saldo,
            })
            .collect(),
        subtotales: resultado
            .subtotales
            .into_iter()
            .map(|s| SubtotalPatrimonioDto {
                moneda: s.moneda,
                total: s.total,
            })
            .collect(),
        consolidado: Some(ConsolidadoDto {
            total: resultado.consolidado.total,
            tasas_usadas: resultado
                .consolidado
                .tasas_usadas
                .into_iter()
                .map(|t| TasaUsadaDto {
                    origen: t.origen,
                    destino: t.destino,
                    valor: t.valor,
                    fecha: t.fecha,
                    fuente: t.fuente,
                    inversa: t.inversa,
                })
                .collect(),
        }),
        faltantes: resultado
            .faltantes
            .into_iter()
            .map(|f| FaltanteDto {
                origen: f.origen,
                destino: f.destino,
                hasta_fecha: f.hasta_fecha,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::cuentas;
    use aplicacion::casos_uso::SolicitudCrearCuenta;
    use aplicacion::puertos::Reloj;
    use infraestructura::RelojSistema;

    fn hoy() -> String {
        RelojSistema.hoy()
    }

    fn tasa(
        origen: &str,
        destino: &str,
        valor: &str,
        fecha: &str,
        fuente: &str,
    ) -> SolicitudRegistrarTasa {
        SolicitudRegistrarTasa {
            origen: origen.to_string(),
            destino: destino.to_string(),
            valor: valor.to_string(),
            fecha: fecha.to_string(),
            fuente: fuente.to_string(),
        }
    }

    fn cuenta(servicios: &Servicios, nombre: &str, moneda: &str, saldo: &str) {
        cuentas::crear(
            servicios,
            SolicitudCrearCuenta {
                nombre: nombre.to_string(),
                tipo: "banco".to_string(),
                moneda: moneda.to_string(),
                saldo_inicial: saldo.to_string(),
            },
        )
        .unwrap();
    }

    #[test]
    fn registra_y_lista_las_tasas_agrupadas_por_par() {
        let servicios = Servicios::en_memoria();

        let registrada =
            registrar_tasa_en(&servicios, tasa("USD", "VES", "887.00", &hoy(), "BCV")).unwrap();
        registrar_tasa_en(&servicios, tasa("USD", "VES", "890", &hoy(), "Paralelo")).unwrap();
        registrar_tasa_en(&servicios, tasa("EUR", "USD", "1.08", &hoy(), "BCE")).unwrap();

        assert_eq!(registrada.par, "USD→VES");
        assert_eq!(registrada.id.len(), 36, "el id es un UUID");

        let pares = listar_tasas_en(&servicios).unwrap();
        assert_eq!(pares.len(), 2);
        assert_eq!(pares[0].par, "USD→VES");
        assert_eq!(pares[0].historial.len(), 2);
        assert_eq!(pares[0].historial[1].fuente, "Paralelo");
        assert_eq!(pares[1].par, "EUR→USD");
    }

    #[test]
    fn el_error_de_una_tasa_indica_su_campo() {
        let servicios = Servicios::en_memoria();
        let campo = |s| registrar_tasa_en(&servicios, s).unwrap_err().campo;

        assert_eq!(campo(tasa("XXX", "VES", "1", &hoy(), "BCV")), "origen");
        assert_eq!(campo(tasa("USD", "USD", "1", &hoy(), "BCV")), "destino");
        assert_eq!(campo(tasa("USD", "VES", "0", &hoy(), "BCV")), "valor");
        assert_eq!(
            campo(tasa("USD", "VES", "1.123456789", &hoy(), "BCV")),
            "valor"
        );
        assert_eq!(campo(tasa("USD", "VES", "1", "2999-01-01", "BCV")), "fecha");
        assert_eq!(campo(tasa("USD", "VES", "1", &hoy(), "  ")), "fuente");
    }

    #[test]
    fn eliminar_quita_la_tasa_del_historial_una_sola_vez() {
        let servicios = Servicios::en_memoria();
        let registrada =
            registrar_tasa_en(&servicios, tasa("USD", "VES", "887", &hoy(), "BCV")).unwrap();

        eliminar_tasa_en(&servicios, &registrada.id).unwrap();

        assert!(listar_tasas_en(&servicios).unwrap().is_empty());
        let error = eliminar_tasa_en(&servicios, &registrada.id).unwrap_err();
        assert_eq!(error.campo, "general");
        assert_eq!(error.mensaje, "Esa tasa ya no existe o ya fue eliminada.");
    }

    #[test]
    fn la_moneda_base_es_usd_hasta_que_se_cambia() {
        let servicios = Servicios::en_memoria();
        assert_eq!(obtener_moneda_base_en(&servicios).unwrap(), "USD");

        assert_eq!(cambiar_moneda_base_en(&servicios, "ves").unwrap(), "VES");
        assert_eq!(obtener_moneda_base_en(&servicios).unwrap(), "VES");

        let error = cambiar_moneda_base_en(&servicios, "XYZ").unwrap_err();
        assert_eq!(error.campo, "codigo");
    }

    #[test]
    fn crea_monedas_propias_y_las_distingue_de_las_de_fabrica() {
        let servicios = Servicios::en_memoria();
        let creada = crear_moneda_en(
            &servicios,
            SolicitudCrearMoneda {
                codigo: "cop".to_string(),
                nombre: "Peso colombiano".to_string(),
                simbolo: "$".to_string(),
                decimales: 0,
            },
        )
        .unwrap();
        assert_eq!(creada.codigo, "COP");

        let monedas = cuentas::listar_monedas_en(&servicios).unwrap();
        let de_fabrica = |codigo: &str| {
            monedas
                .iter()
                .find(|m| m.codigo == codigo)
                .unwrap()
                .de_fabrica
        };
        assert!(de_fabrica("VES"));
        assert!(!de_fabrica("COP"));

        let repetida = crear_moneda_en(
            &servicios,
            SolicitudCrearMoneda {
                codigo: "USD".to_string(),
                nombre: "Otro".to_string(),
                simbolo: "$".to_string(),
                decimales: 2,
            },
        )
        .unwrap_err();
        assert_eq!(repetida.campo, "codigo");
    }

    #[test]
    fn el_patrimonio_da_un_total_parcial_y_dice_que_tasa_falta() {
        let servicios = Servicios::en_memoria();
        cuenta(&servicios, "Dólares", "USD", "100");
        cuenta(&servicios, "Bolívares", "VES", "887");

        let sin_tasa = consultar_patrimonio_en(&servicios, &hoy()).unwrap();
        // Sin tasa VES -> USD solo cuentan los 100 USD.
        assert_eq!(sin_tasa.consolidado.as_ref().unwrap().total, "100.00");
        assert_eq!(sin_tasa.faltantes.len(), 1);
        assert_eq!(sin_tasa.faltantes[0].origen, "VES");
        assert_eq!(sin_tasa.faltantes[0].destino, "USD");

        registrar_tasa_en(&servicios, tasa("USD", "VES", "887", &hoy(), "BCV")).unwrap();

        let con_tasa = consultar_patrimonio_en(&servicios, &hoy()).unwrap();
        let consolidado = con_tasa.consolidado.unwrap();
        assert_eq!(con_tasa.moneda_base, "USD");
        assert_eq!(consolidado.total, "101.00");
        assert!(consolidado.tasas_usadas[0].inversa);
        assert!(con_tasa.faltantes.is_empty());
    }

    #[test]
    fn el_patrimonio_rechaza_fechas_invalidas_en_el_campo_fecha() {
        let servicios = Servicios::en_memoria();

        assert_eq!(
            consultar_patrimonio_en(&servicios, "2999-01-01")
                .unwrap_err()
                .campo,
            "fecha"
        );
        assert_eq!(
            consultar_patrimonio_en(&servicios, "ayer")
                .unwrap_err()
                .campo,
            "fecha"
        );
    }
}
