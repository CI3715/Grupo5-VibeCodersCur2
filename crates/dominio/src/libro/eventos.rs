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

/// Evento de creación de una categoría. Se guarda como JSON y nunca se
/// modifica, igual que [`CuentaCreada`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaCreada {
    pub categoria_id: String,
    pub nombre: String,
    pub tipo: TipoMovimiento,
}

impl CategoriaCreada {
    pub const TIPO: &str = "CategoriaCreada";
}

/// Evento de registro de un movimiento (ingreso o gasto). Un ajuste
/// (creado al corregir otro movimiento) también se guarda con este tipo de
/// evento, con `ajusta_a` en `Some(id del movimiento original)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovimientoRegistrado {
    pub movimiento_id: String,
    pub cuenta_id: String,
    pub categoria_id: String,
    pub tipo: TipoMovimiento,
    /// Texto con los decimales de la moneda de la cuenta ("10.00"). En un
    /// movimiento original siempre es positivo; en un ajuste puede ser
    /// negativo (es la diferencia entre el monto corregido y el original).
    pub monto: String,
    /// Fecha del movimiento ("2026-10-22"). En un ajuste es la fecha en que
    /// se hizo la corrección, no la del movimiento original.
    pub fecha: String,
    /// `Some(id)` si este movimiento es un ajuste que corrige a `id`.
    pub ajusta_a: Option<String>,
}

impl MovimientoRegistrado {
    pub const TIPO: &str = "MovimientoRegistrado";
}

/// Evento que marca un movimiento original como corregido, señalando el
/// ajuste que lo corrigió. Sirve para saber que ya no se puede volver a
/// corregir y para mostrar la relación entre ambos en la interfaz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovimientoCorregido {
    pub movimiento_id: String,
    pub ajuste_id: String,
}

impl MovimientoCorregido {
    pub const TIPO: &str = "MovimientoCorregido";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuenta_creada_se_guarda_con_esta_forma_en_json() {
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
    fn categoria_creada_se_guarda_con_esta_forma_en_json() {
        let evento = CategoriaCreada {
            categoria_id: "cat-1".to_string(),
            nombre: "Sueldo".to_string(),
            tipo: TipoMovimiento::Ingreso,
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "categoria_id": "cat-1",
                "nombre": "Sueldo",
                "tipo": "ingreso",
            })
        );
        assert_eq!(
            serde_json::from_value::<CategoriaCreada>(json).unwrap(),
            evento
        );
    }

    #[test]
    fn movimiento_registrado_se_guarda_con_esta_forma_en_json() {
        let evento = MovimientoRegistrado {
            movimiento_id: "mov-1".to_string(),
            cuenta_id: "c-1".to_string(),
            categoria_id: "cat-1".to_string(),
            tipo: TipoMovimiento::Gasto,
            monto: "50.00".to_string(),
            fecha: "2026-10-22".to_string(),
            ajusta_a: None,
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "movimiento_id": "mov-1",
                "cuenta_id": "c-1",
                "categoria_id": "cat-1",
                "tipo": "gasto",
                "monto": "50.00",
                "fecha": "2026-10-22",
                "ajusta_a": null,
            })
        );
        assert_eq!(
            serde_json::from_value::<MovimientoRegistrado>(json).unwrap(),
            evento
        );
    }

    #[test]
    fn movimiento_corregido_se_guarda_con_esta_forma_en_json() {
        let evento = MovimientoCorregido {
            movimiento_id: "mov-1".to_string(),
            ajuste_id: "mov-2".to_string(),
        };

        let json = serde_json::to_value(&evento).unwrap();

        assert_eq!(
            json,
            serde_json::json!({
                "movimiento_id": "mov-1",
                "ajuste_id": "mov-2",
            })
        );
        assert_eq!(
            serde_json::from_value::<MovimientoCorregido>(json).unwrap(),
            evento
        );
    }
}
