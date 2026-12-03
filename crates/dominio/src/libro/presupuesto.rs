use rust_decimal::Decimal;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPresupuesto {
    EnOrden,
    CercaDelLimite,
    Excedido,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvisoPresupuesto {
    Ninguno,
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
    #[error("No se pudo calcular el avance del presupuesto por desbordamiento.")]
    Desbordamiento,
}

pub fn porcentaje_presupuesto(
    gastado: Decimal,
    limite: Decimal,
) -> Result<Decimal, ErrorEstadoPresupuesto> {
    validar_gastado_y_limite(gastado, limite)?;
    gastado
        .checked_div(limite)
        .and_then(|proporcion| proporcion.checked_mul(Decimal::ONE_HUNDRED))
        .map(|porcentaje| porcentaje.round_dp(0))
        .ok_or(ErrorEstadoPresupuesto::Desbordamiento)
}

pub fn estado_presupuesto(
    gastado: Decimal,
    limite: Decimal,
    umbral_porcentaje: Decimal,
) -> Result<EstadoPresupuesto, ErrorEstadoPresupuesto> {
    validar_gastado_y_limite(gastado, limite)?;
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

fn validar_gastado_y_limite(
    gastado: Decimal,
    limite: Decimal,
) -> Result<(), ErrorEstadoPresupuesto> {
    if gastado < Decimal::ZERO {
        return Err(ErrorEstadoPresupuesto::GastoNegativo);
    }
    if limite <= Decimal::ZERO {
        return Err(ErrorEstadoPresupuesto::LimiteNoPositivo);
    }
    Ok(())
}

pub fn monto_excedido_presupuesto(
    gastado: Decimal,
    limite: Decimal,
) -> Result<Decimal, ErrorEstadoPresupuesto> {
    validar_gastado_y_limite(gastado, limite)?;

    if gastado <= limite {
        return Ok(Decimal::ZERO);
    }

    gastado
        .checked_sub(limite)
        .ok_or(ErrorEstadoPresupuesto::Desbordamiento)
}

pub fn aviso_por_cruce_presupuestario(
    estado_anterior: EstadoPresupuesto,
    estado_posterior: EstadoPresupuesto,
) -> AvisoPresupuesto {
    match (estado_anterior, estado_posterior) {
        (EstadoPresupuesto::EnOrden, EstadoPresupuesto::CercaDelLimite) => {
            AvisoPresupuesto::CercaDelLimite
        }
        (
            EstadoPresupuesto::EnOrden | EstadoPresupuesto::CercaDelLimite,
            EstadoPresupuesto::Excedido,
        ) => AvisoPresupuesto::Excedido,
        _ => AvisoPresupuesto::Ninguno,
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
    fn redondea_el_porcentaje_solo_para_mostrar() {
        let casos = [
            (dec!(20000), dec!(33)),
            (dec!(46610), dec!(78)),
            (dec!(51610), dec!(86)),
            (dec!(60610), dec!(101)),
        ];

        for (gastado, esperado) in casos {
            assert_eq!(
                porcentaje_presupuesto(gastado, dec!(60000)).unwrap(),
                esperado
            );
        }

        let justo_debajo = dec!(47999.99);
        assert_eq!(
            porcentaje_presupuesto(justo_debajo, dec!(60000)).unwrap(),
            dec!(80)
        );
        assert_eq!(
            estado_presupuesto(justo_debajo, dec!(60000), dec!(80)).unwrap(),
            EstadoPresupuesto::EnOrden
        );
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

    #[test]
    fn calcula_el_monto_excedido_sin_redondear() {
        assert_eq!(
            monto_excedido_presupuesto(dec!(60610), dec!(60000)).unwrap(),
            dec!(610)
        );
        assert_eq!(
            monto_excedido_presupuesto(dec!(60000), dec!(60000)).unwrap(),
            Decimal::ZERO
        );
        assert_eq!(
            monto_excedido_presupuesto(dec!(59999.99), dec!(60000)).unwrap(),
            Decimal::ZERO
        );
    }

    #[test]
    fn avisa_solo_al_cruzar_un_estado_y_prioriza_el_mas_grave() {
        use EstadoPresupuesto::{CercaDelLimite, EnOrden, Excedido};

        assert_eq!(
            aviso_por_cruce_presupuestario(EnOrden, CercaDelLimite),
            AvisoPresupuesto::CercaDelLimite
        );
        assert_eq!(
            aviso_por_cruce_presupuestario(CercaDelLimite, Excedido),
            AvisoPresupuesto::Excedido
        );
        assert_eq!(
            aviso_por_cruce_presupuestario(EnOrden, Excedido),
            AvisoPresupuesto::Excedido
        );
        assert_eq!(
            aviso_por_cruce_presupuestario(CercaDelLimite, CercaDelLimite),
            AvisoPresupuesto::Ninguno
        );
        assert_eq!(
            aviso_por_cruce_presupuestario(Excedido, Excedido),
            AvisoPresupuesto::Ninguno
        );
        assert_eq!(
            aviso_por_cruce_presupuestario(CercaDelLimite, EnOrden),
            AvisoPresupuesto::Ninguno
        );
    }
}
