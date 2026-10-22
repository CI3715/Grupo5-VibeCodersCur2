use crate::cambio::{ErrorMonto, Monto};

use super::{Ajuste, Cuenta, Movimiento, TipoMovimiento};

/// Saldo de una cuenta y como se compone (RF-LIB-09):
/// `saldo = saldo_inicial + ingresos - gastos + ajustes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposicionSaldo {
    pub saldo_inicial: Monto,
    pub ingresos: Monto,
    pub gastos: Monto,
    /// Suma de los ajustes, con signo.
    pub ajustes: Monto,
    pub saldo: Monto,
}

/// Calcula el saldo de la cuenta. Ignora movimientos y ajustes de otras cuentas.
pub fn calcular_saldo(
    cuenta: &Cuenta,
    movimientos: &[Movimiento],
    ajustes: &[Ajuste],
) -> Result<ComposicionSaldo, ErrorMonto> {
    let moneda = cuenta.moneda();
    let mut ingresos = Monto::cero(moneda);
    let mut gastos = Monto::cero(moneda);
    let mut total_ajustes = Monto::cero(moneda);

    for movimiento in movimientos.iter().filter(|m| m.cuenta_id() == cuenta.id()) {
        match movimiento.tipo() {
            TipoMovimiento::Ingreso => ingresos = ingresos.sumar(movimiento.monto())?,
            TipoMovimiento::Gasto => gastos = gastos.sumar(movimiento.monto())?,
        }
    }
    for ajuste in ajustes.iter().filter(|a| a.cuenta_id() == cuenta.id()) {
        total_ajustes = total_ajustes.sumar(ajuste.diferencia())?;
    }

    let saldo = cuenta
        .saldo_inicial()
        .cantidad()
        .checked_add(ingresos.cantidad())
        .and_then(|s| s.checked_sub(gastos.cantidad()))
        .and_then(|s| s.checked_add(total_ajustes.cantidad()))
        .ok_or(ErrorMonto::Desbordamiento)?;

    Ok(ComposicionSaldo {
        saldo_inicial: cuenta.saldo_inicial().clone(),
        ingresos,
        gastos,
        ajustes: total_ajustes,
        saldo: Monto::nuevo(saldo, moneda)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::catalogo_de_fabrica;
    use crate::libro::{Categoria, Fecha, IdCategoria, IdCuenta, IdMovimiento, TipoCuenta};

    fn cuenta(id: &str) -> Cuenta {
        Cuenta::crear(
            IdCuenta::nuevo(id),
            "Banco",
            TipoCuenta::Banco,
            &catalogo_de_fabrica()[1],
            "1000",
        )
        .unwrap()
    }

    fn movimiento(cuenta: &Cuenta, id: &str, tipo: TipoMovimiento, monto: &str) -> Movimiento {
        let categoria = Categoria::nueva(IdCategoria::nuevo("cat"), "Varios", tipo);
        Movimiento::registrar(
            IdMovimiento::nuevo(id),
            cuenta,
            tipo,
            monto,
            "2026-10-15",
            &categoria,
            Fecha::desde_texto("2026-10-20").unwrap(),
        )
        .unwrap()
    }

    fn texto(monto: &Monto) -> String {
        monto.cantidad().to_string()
    }

    #[test]
    fn sin_movimientos_el_saldo_es_el_inicial() {
        let composicion = calcular_saldo(&cuenta("c-1"), &[], &[]).unwrap();

        assert_eq!(texto(&composicion.saldo), "1000.00");
        assert_eq!(texto(&composicion.ingresos), "0.00");
        assert_eq!(texto(&composicion.gastos), "0.00");
        assert_eq!(texto(&composicion.ajustes), "0.00");
    }

    #[test]
    fn muestra_cada_parte_del_saldo() {
        let c = cuenta("c-1");
        let sueldo = movimiento(&c, "m-1", TipoMovimiento::Ingreso, "500");
        let comida = movimiento(&c, "m-2", TipoMovimiento::Gasto, "100");
        let ajuste =
            Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &comida, &[], "80").unwrap();

        let composicion = calcular_saldo(&c, &[sueldo, comida], &[ajuste]).unwrap();

        assert_eq!(texto(&composicion.saldo_inicial), "1000.00");
        assert_eq!(texto(&composicion.ingresos), "500.00");
        assert_eq!(texto(&composicion.gastos), "100.00");
        assert_eq!(texto(&composicion.ajustes), "20.00");
        assert_eq!(texto(&composicion.saldo), "1420.00");
    }

    #[test]
    fn un_gasto_puede_dejar_el_saldo_en_negativo() {
        let c = cuenta("c-1");
        let gasto = movimiento(&c, "m-1", TipoMovimiento::Gasto, "1500");

        assert_eq!(
            texto(&calcular_saldo(&c, &[gasto], &[]).unwrap().saldo),
            "-500.00"
        );
    }

    #[test]
    fn ignora_lo_de_otras_cuentas() {
        let c1 = cuenta("c-1");
        let c2 = cuenta("c-2");
        let de_otra = movimiento(&c2, "m-1", TipoMovimiento::Gasto, "300");
        let ajuste_de_otra =
            Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &de_otra, &[], "200").unwrap();

        let composicion = calcular_saldo(&c1, &[de_otra], &[ajuste_de_otra]).unwrap();

        assert_eq!(texto(&composicion.saldo), "1000.00");
    }
}
