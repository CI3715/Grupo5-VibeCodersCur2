//! Comandos Tauri de cuentas: `listar_monedas`, `listar_cuentas` y `crear_cuenta`.
//!
//! Cada comando solo toma las piezas ya armadas en la raíz de composición
//! (`crate::composicion`) y llama al caso de uso del crate `aplicacion`.
//! Los tipos `...Dto` de este archivo son el contrato con la interfaz: los
//! montos viajan siempre como texto ("1250.50") y la UI solo los formatea.

use std::fmt::Debug;

use aplicacion::casos_uso::{
    CrearCuenta, ErrorCrearCuenta, ListarCuentas, ListarMonedas, SolicitudCrearCuenta,
};
use dominio::cambio::catalogo_de_fabrica;
use dominio::libro::Cuenta;
use serde::Serialize;
use tauri::State;

use crate::composicion::Servicios;

/// Moneda del catálogo, como la muestra el selector del formulario.
#[derive(Debug, Clone, Serialize)]
pub struct MonedaDto {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
    /// true para VES, USD, EUR y USDT, que no se pueden modificar ni eliminar.
    pub de_fabrica: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CuentaDto {
    pub id: String,
    pub nombre: String,
    pub tipo: String,
    pub moneda: String,
    pub saldo: String,
}

/// Suma de saldos de una sola moneda (nunca se mezclan monedas).
#[derive(Debug, Serialize)]
pub struct SubtotalDto {
    pub moneda: String,
    pub total: String,
}

#[derive(Debug, Serialize)]
pub struct ListadoCuentasDto {
    pub cuentas: Vec<CuentaDto>,
    pub subtotales: Vec<SubtotalDto>,
}

/// Error que la interfaz muestra junto al campo que falla. Llega al `catch`
/// de `invoke` como `{ campo, mensaje }`. Los errores que no son de un campo
/// (por ejemplo, de la base de datos) usan `campo: "general"`.
#[derive(Debug, Serialize, PartialEq)]
pub struct ErrorCampoDto {
    pub campo: String,
    pub mensaje: String,
}

impl ErrorCampoDto {
    /// Error inesperado: el detalle técnico va al log y la interfaz recibe un
    /// mensaje sin trazas.
    pub(crate) fn general(detalle: impl Debug, mensaje: &str) -> Self {
        log::error!("{detalle:?}");
        Self {
            campo: "general".to_string(),
            mensaje: mensaje.to_string(),
        }
    }
}

#[tauri::command]
pub fn listar_monedas(servicios: State<'_, Servicios>) -> Result<Vec<MonedaDto>, ErrorCampoDto> {
    listar_monedas_en(&servicios)
}

#[tauri::command]
pub fn listar_cuentas(servicios: State<'_, Servicios>) -> Result<ListadoCuentasDto, ErrorCampoDto> {
    listar(&servicios)
}

/// La interfaz envía los campos sueltos: `invoke('crear_cuenta', { nombre, tipo,
/// moneda, saldo_inicial })`. `rename_all` hace que `saldo_inicial` se reciba
/// tal cual (por defecto Tauri esperaría `saldoInicial`).
#[tauri::command(rename_all = "snake_case")]
pub fn crear_cuenta(
    servicios: State<'_, Servicios>,
    nombre: String,
    tipo: String,
    moneda: String,
    saldo_inicial: String,
) -> Result<CuentaDto, ErrorCampoDto> {
    crear(
        &servicios,
        SolicitudCrearCuenta {
            nombre,
            tipo,
            moneda,
            saldo_inicial,
        },
    )
}

pub(crate) fn listar_monedas_en(servicios: &Servicios) -> Result<Vec<MonedaDto>, ErrorCampoDto> {
    const NO_SE_PUDO_LEER: &str = "No se pudieron cargar las monedas. Intenta de nuevo.";

    // Lee el almacen porque ahora incluye las monedas propias
    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    let monedas = ListarMonedas::nuevo(&*almacen)
        .ejecutar()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    let fabrica = catalogo_de_fabrica();

    Ok(monedas
        .into_iter()
        .map(|moneda| MonedaDto {
            de_fabrica: fabrica.iter().any(|f| f.codigo() == moneda.codigo),
            codigo: moneda.codigo,
            nombre: moneda.nombre,
            simbolo: moneda.simbolo,
            decimales: moneda.decimales,
        })
        .collect())
}

pub(crate) fn listar(servicios: &Servicios) -> Result<ListadoCuentasDto, ErrorCampoDto> {
    const NO_SE_PUDO_LEER: &str = "No se pudieron cargar las cuentas. Intenta de nuevo.";

    let almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;
    let resultado = ListarCuentas::nuevo(&*almacen)
        .ejecutar()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_LEER))?;

    Ok(ListadoCuentasDto {
        cuentas: resultado
            .cuentas
            .into_iter()
            .map(|c| CuentaDto {
                id: c.id,
                nombre: c.nombre,
                tipo: c.tipo,
                moneda: c.moneda,
                saldo: c.saldo,
            })
            .collect(),
        subtotales: resultado
            .subtotales
            .into_iter()
            .map(|s| SubtotalDto {
                moneda: s.moneda,
                total: s.total,
            })
            .collect(),
    })
}

pub(crate) fn crear(
    servicios: &Servicios,
    solicitud: SolicitudCrearCuenta,
) -> Result<CuentaDto, ErrorCampoDto> {
    const NO_SE_PUDO_GUARDAR: &str = "No se pudo guardar la cuenta. Intenta de nuevo.";

    let mut almacen = servicios
        .almacen
        .lock()
        .map_err(|e| ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR))?;
    let cuenta = CrearCuenta::nuevo(
        &mut *almacen,
        &servicios.reloj,
        &servicios.generador_ids,
        &servicios.dispositivo,
    )
    .ejecutar(solicitud)
    .map_err(|error| match error {
        ErrorCrearCuenta::Validacion(e) => ErrorCampoDto {
            campo: e.campo().to_string(),
            mensaje: e.to_string(),
        },
        ErrorCrearCuenta::Almacen(e) => ErrorCampoDto::general(e, NO_SE_PUDO_GUARDAR),
    })?;

    Ok(cuenta_a_dto(&cuenta))
}

fn cuenta_a_dto(cuenta: &Cuenta) -> CuentaDto {
    CuentaDto {
        id: cuenta.id().valor().to_string(),
        nombre: cuenta.nombre().to_string(),
        tipo: cuenta.tipo().codigo().to_string(),
        moneda: cuenta.moneda().codigo().to_string(),
        saldo: cuenta.saldo().cantidad().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solicitud(nombre: &str, tipo: &str, moneda: &str, saldo: &str) -> SolicitudCrearCuenta {
        SolicitudCrearCuenta {
            nombre: nombre.to_string(),
            tipo: tipo.to_string(),
            moneda: moneda.to_string(),
            saldo_inicial: saldo.to_string(),
        }
    }

    #[test]
    fn crea_y_lista_con_subtotales_por_moneda() {
        let servicios = Servicios::en_memoria();
        let creada = crear(
            &servicios,
            solicitud("Cartera", "efectivo", "VES", "1250.5"),
        )
        .unwrap();
        crear(&servicios, solicitud("Banco", "banco", "VES", "300")).unwrap();
        crear(&servicios, solicitud("Ahorro", "billetera", "USD", "10")).unwrap();

        assert_eq!(creada.saldo, "1250.50");
        assert_eq!(creada.id.len(), 36, "el id es un UUID");

        let listado = listar(&servicios).unwrap();
        assert_eq!(listado.cuentas.len(), 3);
        let total = |moneda: &str| {
            listado
                .subtotales
                .iter()
                .find(|s| s.moneda == moneda)
                .map(|s| s.total.as_str())
        };
        assert_eq!(total("VES"), Some("1550.50"));
        assert_eq!(total("USD"), Some("10.00"));
    }

    #[test]
    fn el_error_indica_el_campo_que_falla() {
        let servicios = Servicios::en_memoria();
        crear(&servicios, solicitud("Cartera", "efectivo", "VES", "0")).unwrap();

        let campo = |n, t, m, s| crear(&servicios, solicitud(n, t, m, s)).unwrap_err().campo;

        assert_eq!(campo("  ", "efectivo", "VES", "0"), "nombre");
        assert_eq!(campo("CARTERA", "efectivo", "VES", "0"), "nombre");
        assert_eq!(campo("Otra", "cripto", "VES", "0"), "tipo");
        assert_eq!(campo("Otra", "efectivo", "BTC", "0"), "moneda");
        assert_eq!(campo("Otra", "efectivo", "VES", "10.505"), "saldo_inicial");
        assert_eq!(campo("Otra", "efectivo", "VES", "-1"), "saldo_inicial");
    }

    #[test]
    fn el_error_llega_a_la_interfaz_como_campo_y_mensaje() {
        let servicios = Servicios::en_memoria();
        let error = crear(&servicios, solicitud("", "efectivo", "VES", "0")).unwrap_err();

        assert_eq!(
            serde_json::to_value(error).unwrap(),
            serde_json::json!({
                "campo": "nombre",
                "mensaje": "El nombre de la cuenta no puede estar vacío."
            })
        );
    }
}
