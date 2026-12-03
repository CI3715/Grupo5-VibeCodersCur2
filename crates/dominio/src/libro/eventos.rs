use serde::{Deserialize, Serialize};

use super::{TipoCuenta, TipoMovimiento};

/// Evento de creacion de una cuenta. Se guarda como JSON y nunca se modifica:
/// si se agregan campos, deben tener valor por defecto para leer eventos viejos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuentaCreada {
    pub cuenta_id: String,
    pub nombre: String,
    pub tipo: TipoCuenta,
    /// Codigo de la moneda ("USD").
    pub moneda: String,
    /// Texto con los decimales de la moneda ("10.00").
    pub saldo_inicial: String,
}

impl CuentaCreada {
    /// Valor de la columna `tipo` en el almacen de eventos.
    pub const TIPO: &str = "CuentaCreada";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaCreada {
    pub categoria_id: String,
    pub nombre: String,
    pub tipo: TipoMovimiento,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padre_id: Option<String>,
}

impl CategoriaCreada {
    pub const TIPO: &str = "CategoriaCreada";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaRenombrada {
    pub categoria_id: String,
    pub nombre: String,
}

impl CategoriaRenombrada {
    pub const TIPO: &str = "CategoriaRenombrada";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaArchivada {
    pub categoria_id: String,
}

impl CategoriaArchivada {
    pub const TIPO: &str = "CategoriaArchivada";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaEliminada {
    pub categoria_id: String,
}

impl CategoriaEliminada {
    pub const TIPO: &str = "CategoriaEliminada";
}

/// Define o modifica el presupuesto mensual de una categoría.
/// Los cambios aplican desde el mes indicado y no alteran
/// los presupuestos de meses anteriores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresupuestoDefinido {
    pub categoria_id: String,

    /// Monto positivo representado como texto decimal.
    pub limite: String,

    /// Código de moneda, por ejemplo "VES".
    pub moneda: String,

    /// Proporción entre 0 y 1. Ejemplo: "0.8" equivale a 80%.
    pub umbral: String,

    /// Primer mes de vigencia: "AAAA-MM".
    pub desde_mes: String,
}

impl PresupuestoDefinido {
    pub const TIPO: &str = "PresupuestoDefinido";
}

/// Quita un presupuesto desde un mes determinado.
/// No modifica los presupuestos históricos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresupuestoQuitado {
    pub categoria_id: String,

    /// Opcional para conservar compatibilidad con registros
    /// anteriores que solo contienen categoria_id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desde_mes: Option<String>,
}

impl PresupuestoQuitado {
    pub const TIPO: &str = "PresupuestoQuitado";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovimientoRegistrado {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub tipo: TipoMovimiento,
    /// En la moneda de la cuenta, positivo ("25.50").
    pub monto: String,
    /// "AAAA-MM-DD".
    pub fecha: String,
    pub categoria_id: String,
    /// Texto opcional asociado al movimiento.
    ///
    /// `default` permite leer eventos antiguos que todavía
    /// no tenían este campo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nota: Option<String>,
}

impl MovimientoRegistrado {
    pub const TIPO: &str = "MovimientoRegistrado";
}

/// Ajuste que corrige un movimiento. El original no se toca.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovimientoCorregido {
    pub ajuste_id: String,
    pub cuenta_id: String,
    /// Movimiento original corregido.
    pub movimiento_id: String,
    /// Monto que debio tener el original ("80.00").
    pub monto_correcto: String,
    /// Efecto del ajuste en el saldo, con signo ("20.00" o "-20.00").
    pub diferencia: String,
    /// La del original, "AAAA-MM-DD".
    pub fecha: String,
}

impl MovimientoCorregido {
    pub const TIPO: &str = "MovimientoCorregido";
}

/// Evento que representa el registro de una tasa de cambio.
///
/// Mantiene exactamente la estructura acordada con infraestructura
/// para evitar conversiones o estructuras duplicadas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasaRegistrada {
    pub tasa_id: String,
    pub origen: String,
    pub destino: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
}

impl TasaRegistrada {
    pub const TIPO: &str = "TasaRegistrada";
}

/// Evento que marca una tasa como eliminada.
///
/// La tasa original nunca se modifica ni se borra del libro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasaEliminada {
    pub tasa_id: String,
}

impl TasaEliminada {
    pub const TIPO: &str = "TasaEliminada";
}

/// Evento que cambia la moneda utilizada para presentar
/// el patrimonio consolidado.
///
/// Cambiar la moneda base no modifica cuentas ni movimientos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonedaBaseCambiada {
    pub codigo: String,
}

impl MonedaBaseCambiada {
    pub const TIPO: &str = "MonedaBaseCambiada";
}

/// Parte de un gasto de grupo aplicada al libro local del usuario.
///
/// `origen_id` es el id del cambio del servidor que lo originó (ver
/// `GET /cambios`): además de la columna `id` propia de este evento, el
/// almacén guarda `origen_id` en su propio índice único como segunda
/// línea de defensa de INV-13/INV-15 — aplicar el mismo cambio dos veces
/// no debe duplicar nada, aunque `id` se generara distinto cada vez.
///
/// `monto` siempre es positivo. Es un gasto del usuario y reduce el saldo
/// igual que cualquier otro `MovimientoRegistrado` de tipo Gasto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GastoDeGrupoAplicado {
    pub origen_id: String,
    pub cuenta_id: String,
    pub grupo_id: String,
    /// Categoría local elegida al aplicar la parte; si no había una,
    /// se usa "Otros gastos".
    #[serde(default = "categoria_otros_gastos")]
    pub categoria_id: String,
    pub grupo_nombre: String,
    pub gasto_id: String,
    pub concepto: String,
    /// Monto positivo de la parte asignada, en la moneda de la cuenta.
    pub monto: String,
    /// "AAAA-MM-DD".
    pub fecha: String,
    pub con_residuo: bool,
}

fn categoria_otros_gastos() -> String {
    "cat-otros-gastos".to_string()
}

impl GastoDeGrupoAplicado {
    pub const TIPO: &str = "GastoDeGrupoAplicado";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gasto_de_grupo_antiguo_sin_categoria_usa_otros_gastos() {
        let json = serde_json::json!({
            "origen_id": "cambio-1",
            "cuenta_id": "cuenta-1",
            "grupo_id": "grupo-1",
            "grupo_nombre": "Viaje",
            "gasto_id": "gasto-1",
            "concepto": "Cena",
            "monto": "10.00",
            "fecha": "2026-11-20",
            "con_residuo": false
        });

        let evento: GastoDeGrupoAplicado = serde_json::from_value(json).unwrap();

        assert_eq!(evento.categoria_id, "cat-otros-gastos");
    }

    #[test]
    fn se_guarda_con_esta_forma_en_json() {
        let evento = CuentaCreada {
            cuenta_id: "c-1".to_string(),
            nombre: "Banesco".to_string(),
            tipo: TipoCuenta::Banco,
            moneda: "VES".to_string(),
            saldo_inicial: "1250.50".to_string(),
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "cuenta_id": "c-1",
                "nombre": "Banesco",
                "tipo": "banco",
                "moneda": "VES",
                "saldo_inicial": "1250.50"
            })
        );
        assert_eq!(
            serde_json::from_value::<CuentaCreada>(json).unwrap(),
            evento
        );
    }

    #[test]
    fn presupuesto_definido_se_serializa_correctamente() {
        let evento = PresupuestoDefinido {
            categoria_id: "cat-alimentacion".to_string(),
            limite: "60000.00".to_string(),
            moneda: "VES".to_string(),
            umbral: "0.8".to_string(),
            desde_mes: "2026-11".to_string(),
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "categoria_id": "cat-alimentacion",
                "limite": "60000.00",
                "moneda": "VES",
                "umbral": "0.8",
                "desde_mes": "2026-11"
            })
        );

        let recuperado: PresupuestoDefinido = serde_json::from_value(json).unwrap();

        assert_eq!(recuperado, evento);
    }

    #[test]
    fn presupuesto_quitado_admite_eventos_sin_desde_mes() {
        let json = serde_json::json!({
            "categoria_id": "cat-alimentacion"
        });

        let evento: PresupuestoQuitado = serde_json::from_value(json).unwrap();

        assert_eq!(evento.categoria_id, "cat-alimentacion");
        assert_eq!(evento.desde_mes, None);
    }

    #[test]
    fn presupuesto_quitado_guarda_el_mes_cuando_se_indica() {
        let evento = PresupuestoQuitado {
            categoria_id: "cat-alimentacion".to_string(),
            desde_mes: Some("2026-12".to_string()),
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(json["desde_mes"], "2026-12");
    }
}
