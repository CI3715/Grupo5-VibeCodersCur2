//! Comandos Tauri de cuentas: `listar_monedas`, `listar_cuentas` y `crear_cuenta`.
//!
//! Los tipos de este archivo son el contrato acordado con la interfaz
//! (ver cliente/src/services). Los montos viajan siempre como texto
//! ("1250.50") para no perder precisión; la UI solo los formatea.
//!
//! TEMPORAL: mientras no existan los crates `dominio` y `aplicacion`, los
//! comandos usan `AlmacenTemporal`, un almacén en memoria con validaciones
//! mínimas para poder probar la pantalla dentro de Tauri. Cuando estén los
//! casos de uso (CrearCuenta, ListarCuentas, ListarMonedas), cada comando
//! solo debe armar las piezas y llamarlos; este almacén se elimina.

use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

/// Moneda del catálogo, como la muestra el selector del formulario.
#[derive(Debug, Clone, Serialize)]
pub struct MonedaDto {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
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

/// Error de validación que la interfaz muestra junto al campo que falla.
/// Llega al `catch` de `invoke` como `{ campo, mensaje }`.
#[derive(Debug, Serialize, PartialEq)]
pub struct ErrorCampoDto {
    pub campo: String,
    pub mensaje: String,
}

impl ErrorCampoDto {
    fn new(campo: &str, mensaje: &str) -> Self {
        Self {
            campo: campo.to_string(),
            mensaje: mensaje.to_string(),
        }
    }
}

#[tauri::command]
pub fn listar_monedas(almacen: State<'_, AlmacenTemporal>) -> Vec<MonedaDto> {
    almacen.monedas()
}

#[tauri::command]
pub fn listar_cuentas(almacen: State<'_, AlmacenTemporal>) -> ListadoCuentasDto {
    almacen.listar()
}

/// La interfaz envía los campos sueltos: `invoke('crear_cuenta', { nombre, tipo,
/// moneda, saldo_inicial })`. `rename_all` hace que `saldo_inicial` se reciba
/// tal cual (por defecto Tauri esperaría `saldoInicial`).
#[tauri::command(rename_all = "snake_case")]
pub fn crear_cuenta(
    almacen: State<'_, AlmacenTemporal>,
    nombre: String,
    tipo: String,
    moneda: String,
    saldo_inicial: String,
) -> Result<CuentaDto, ErrorCampoDto> {
    almacen.crear(&nombre, &tipo, &moneda, &saldo_inicial)
}

// ---------------------------------------------------------------------------
// TEMPORAL: se reemplaza por los casos de uso del crate `aplicacion`.
// ---------------------------------------------------------------------------

const TIPOS_CUENTA: [&str; 3] = ["efectivo", "banco", "billetera digital"];

#[derive(Default)]
pub struct AlmacenTemporal {
    cuentas: Mutex<Vec<CuentaDto>>,
}

impl AlmacenTemporal {
    fn monedas(&self) -> Vec<MonedaDto> {
        [
            ("VES", "Bolívar", "Bs."),
            ("USD", "Dólar estadounidense", "$"),
            ("EUR", "Euro", "€"),
            ("USDT", "Tether", "USDT"),
        ]
        .into_iter()
        .map(|(codigo, nombre, simbolo)| MonedaDto {
            codigo: codigo.to_string(),
            nombre: nombre.to_string(),
            simbolo: simbolo.to_string(),
            decimales: 2,
        })
        .collect()
    }

    fn listar(&self) -> ListadoCuentasDto {
        let cuentas = self.cuentas.lock().unwrap().clone();

        let mut subtotales: Vec<(String, i128)> = Vec::new();
        for cuenta in &cuentas {
            let centimos = a_centimos(&cuenta.saldo).unwrap_or(0);
            match subtotales.iter_mut().find(|(m, _)| *m == cuenta.moneda) {
                Some((_, total)) => *total += centimos,
                None => subtotales.push((cuenta.moneda.clone(), centimos)),
            }
        }

        ListadoCuentasDto {
            cuentas,
            subtotales: subtotales
                .into_iter()
                .map(|(moneda, total)| SubtotalDto {
                    moneda,
                    total: desde_centimos(total),
                })
                .collect(),
        }
    }

    fn crear(
        &self,
        nombre: &str,
        tipo: &str,
        moneda: &str,
        saldo_inicial: &str,
    ) -> Result<CuentaDto, ErrorCampoDto> {
        let nombre = nombre.trim();
        let mut cuentas = self.cuentas.lock().unwrap();

        if nombre.is_empty() {
            return Err(ErrorCampoDto::new("nombre", "El nombre es obligatorio."));
        }
        if cuentas
            .iter()
            .any(|c| c.nombre.to_lowercase() == nombre.to_lowercase())
        {
            return Err(ErrorCampoDto::new(
                "nombre",
                "Ya existe una cuenta con ese nombre.",
            ));
        }
        if !TIPOS_CUENTA.contains(&tipo) {
            return Err(ErrorCampoDto::new(
                "tipo",
                "Selecciona un tipo de cuenta válido.",
            ));
        }
        if !self.monedas().iter().any(|m| m.codigo == moneda) {
            return Err(ErrorCampoDto::new(
                "moneda",
                "Selecciona una moneda del catálogo.",
            ));
        }
        let centimos = a_centimos(saldo_inicial.trim()).ok_or_else(|| {
            ErrorCampoDto::new(
                "saldo_inicial",
                "Escribe un monto válido con hasta 2 decimales, por ejemplo 10.50.",
            )
        })?;

        let cuenta = CuentaDto {
            id: format!("temporal-{}", cuentas.len() + 1),
            nombre: nombre.to_string(),
            tipo: tipo.to_string(),
            moneda: moneda.to_string(),
            saldo: desde_centimos(centimos),
        };
        cuentas.push(cuenta.clone());
        Ok(cuenta)
    }
}

/// "1250.5" -> 125050. Acepta signo, punto decimal y hasta 2 decimales.
fn a_centimos(texto: &str) -> Option<i128> {
    let (negativo, digitos) = match texto.strip_prefix('-') {
        Some(resto) => (true, resto),
        None => (false, texto),
    };
    let (entero, decimales) = digitos.split_once('.').unwrap_or((digitos, ""));

    let solo_digitos = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if entero.is_empty() || decimales.len() > 2 || !solo_digitos(entero) || !solo_digitos(decimales)
    {
        return None;
    }

    let valor =
        entero.parse::<i128>().ok()? * 100 + format!("{decimales:0<2}").parse::<i128>().ok()?;
    Some(if negativo { -valor } else { valor })
}

/// 125050 -> "1250.50"
fn desde_centimos(centimos: i128) -> String {
    let signo = if centimos < 0 { "-" } else { "" };
    let absoluto = centimos.abs();
    format!("{signo}{}.{:02}", absoluto / 100, absoluto % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crea_y_lista_con_subtotales_por_moneda() {
        let almacen = AlmacenTemporal::default();
        almacen
            .crear("Cartera", "efectivo", "VES", "1250.5")
            .unwrap();
        almacen.crear("Banco", "banco", "VES", "300").unwrap();
        almacen.crear("Ahorro", "banco", "USD", "10.00").unwrap();

        let listado = almacen.listar();

        assert_eq!(listado.cuentas.len(), 3);
        assert_eq!(listado.cuentas[0].saldo, "1250.50");
        let total = |moneda: &str| {
            listado
                .subtotales
                .iter()
                .find(|s| s.moneda == moneda)
                .map(|s| s.total.clone())
        };
        assert_eq!(total("VES").as_deref(), Some("1550.50"));
        assert_eq!(total("USD").as_deref(), Some("10.00"));
    }

    #[test]
    fn indica_el_campo_que_falla() {
        let almacen = AlmacenTemporal::default();
        almacen.crear("Cartera", "efectivo", "VES", "0").unwrap();

        let campo = |n, t, m, s| almacen.crear(n, t, m, s).unwrap_err().campo;

        assert_eq!(campo("  ", "efectivo", "VES", "0"), "nombre");
        assert_eq!(campo("CARTERA", "efectivo", "VES", "0"), "nombre");
        assert_eq!(campo("Otra", "tarjeta", "VES", "0"), "tipo");
        assert_eq!(campo("Otra", "efectivo", "BTC", "0"), "moneda");
        assert_eq!(campo("Otra", "efectivo", "VES", "10.505"), "saldo_inicial");
        assert_eq!(
            campo("Otra", "efectivo", "VES", "1.250,50"),
            "saldo_inicial"
        );
    }

    #[test]
    fn error_se_serializa_como_campo_y_mensaje() {
        let json = serde_json::to_value(ErrorCampoDto::new("nombre", "x")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "campo": "nombre", "mensaje": "x" })
        );
    }
}
