use rust_decimal::Decimal;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPresupuesto {
    EnOrden,
    CercaDelLimite,
    Excedido,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorEstadoPresupuesto {
    #[error("El gasto acumulado no puede ser negativo.")]
    GastoNegativo,
    #[error("El límite del presupuesto debe ser mayor que cero.")]
    LimiteNoPositivo,
    #[error("El umbral debe estar entre 1% y 99%.")]
    UmbralFueraDeRango,
    #[error("No se pudo comparar el avance del presupuesto por desbordamiento.")]
    Desbordamiento,
}

pub fn estado_presupuesto(
    gastado: Decimal,
    limite: Decimal,
    umbral_porcentaje: Decimal,
) -> Result<EstadoPresupuesto, ErrorEstadoPresupuesto> {
    if gastado < Decimal::ZERO {
        return Err(ErrorEstadoPresupuesto::GastoNegativo);
    }
    if limite <= Decimal::ZERO {
        return Err(ErrorEstadoPresupuesto::LimiteNoPositivo);
    }
    if umbral_porcentaje < Decimal::ONE || umbral_porcentaje > Decimal::from(99) {
        return Err(ErrorEstadoPresupuesto::UmbralFueraDeRango);
    }

    if gastado > limite {
        return Ok(EstadoPresupuesto::Excedido);
    }

    let gastado_por_cien = gastado
        .checked_mul(Decimal::ONE_HUNDRED)
        .ok_or(ErrorEstadoPresupuesto::Desbordamiento)?;
    let limite_por_umbral = limite
        .checked_mul(umbral_porcentaje)
        .ok_or(ErrorEstadoPresupuesto::Desbordamiento)?;

    if gastado_por_cien >= limite_por_umbral {
        Ok(EstadoPresupuesto::CercaDelLimite)
    } else {
        Ok(EstadoPresupuesto::EnOrden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn determina_el_estado_del_ejemplo_de_presupuesto() {
        let casos = [
            (dec!(20000), EstadoPresupuesto::EnOrden),
            (dec!(46610), EstadoPresupuesto::EnOrden),
            (dec!(51610), EstadoPresupuesto::CercaDelLimite),
            (dec!(60610), EstadoPresupuesto::Excedido),
        ];

        for (gastado, esperado) in casos {
            assert_eq!(
                estado_presupuesto(gastado, dec!(60000), dec!(80)).unwrap(),
                esperado
            );
        }
    }

    #[test]
    fn el_umbral_se_compara_con_precision_decimal() {
        assert_eq!(
            estado_presupuesto(dec!(48000), dec!(60000), dec!(80)).unwrap(),
            EstadoPresupuesto::CercaDelLimite
        );
        assert_eq!(
            estado_presupuesto(dec!(47999.99), dec!(60000), dec!(80)).unwrap(),
            EstadoPresupuesto::EnOrden
        );
    }

    #[test]
    fn rechaza_datos_que_no_forman_un_presupuesto_valido() {
        assert_eq!(
            estado_presupuesto(dec!(-1), dec!(60000), dec!(80)),
            Err(ErrorEstadoPresupuesto::GastoNegativo)
        );
        assert_eq!(
            estado_presupuesto(dec!(0), dec!(0), dec!(80)),
            Err(ErrorEstadoPresupuesto::LimiteNoPositivo)
        );
        assert_eq!(
            estado_presupuesto(dec!(0), dec!(60000), dec!(100)),
            Err(ErrorEstadoPresupuesto::UmbralFueraDeRango)
        );
    }
}
