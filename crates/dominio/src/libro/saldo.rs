use crate::cambio::{ErrorMonto, Monto};

use super::{Cuenta, Movimiento, TipoMovimiento};

/// Saldo actual de una cuenta, desglosado en cómo se compone: el saldo
/// inicial más los ingresos y menos los gastos (incluidos los ajustes, que
/// ya traen el signo correcto por ser una diferencia).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposicionSaldo {
    pub saldo_inicial: Monto,
    pub ingresos: Monto,
    pub gastos: Monto,
    pub saldo_actual: Monto,
}

/// Calcula el saldo actual de `cuenta` a partir de su saldo inicial y
/// `movimientos` (deben ser todos de esa cuenta; esto no se valida aquí).
/// Nunca mezcla monedas: todo movimiento de una cuenta usa la moneda de esa
/// cuenta, fijada al validarlo con [`Movimiento::registrar`].
pub fn calcular_saldo(
    cuenta: &Cuenta,
    movimientos: &[Movimiento],
) -> Result<ComposicionSaldo, ErrorMonto> {
    let moneda = cuenta.moneda();
    let mut ingresos = Monto::cero(moneda);
    let mut gastos = Monto::cero(moneda);

    for movimiento in movimientos {
        match movimiento.tipo() {
            TipoMovimiento::Ingreso => ingresos = ingresos.sumar(movimiento.monto())?,
            TipoMovimiento::Gasto => gastos = gastos.sumar(movimiento.monto())?,
        }
    }

    let saldo_actual = cuenta
        .saldo_inicial()
        .sumar(&ingresos)?
        .diferencia(&gastos)?;

    Ok(ComposicionSaldo {
        saldo_inicial: cuenta.saldo_inicial().clone(),
        ingresos,
        gastos,
        saldo_actual,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::catalogo_de_fabrica;
    use crate::libro::{Categoria, IdCategoria, IdCuenta, IdMovimiento, TipoCuenta};

    fn usd() -> crate::cambio::Moneda {
        catalogo_de_fabrica()
            .into_iter()
            .find(|m| m.codigo() == "USD")
            .unwrap()
    }

    fn cuenta(saldo_inicial: &str) -> Cuenta {
        Cuenta::crear(
            IdCuenta::nuevo("c-1"),
            "Efectivo",
            TipoCuenta::Efectivo,
            &usd(),
            saldo_inicial,
        )
        .unwrap()
    }

    fn movimiento(id: &str, tipo: TipoMovimiento, monto: &str) -> Movimiento {
        let categoria = Categoria::crear(IdCategoria::nuevo("cat-1"), "Cat", tipo).unwrap();
        Movimiento::registrar(
            IdMovimiento::nuevo(id),
            &cuenta("0"),
            &categoria,
            tipo,
            monto,
            "2026-10-20",
            "2026-10-22",
        )
        .unwrap()
    }

    #[test]
    fn sin_movimientos_el_saldo_actual_es_el_inicial() {
        let composicion = calcular_saldo(&cuenta("100.00"), &[]).unwrap();

        assert_eq!(composicion.ingresos.cantidad().to_string(), "0.00");
        assert_eq!(composicion.gastos.cantidad().to_string(), "0.00");
        assert_eq!(composicion.saldo_actual.cantidad().to_string(), "100.00");
    }

    #[test]
    fn suma_ingresos_y_resta_gastos() {
        let movimientos = vec![
            movimiento("mov-1", TipoMovimiento::Ingreso, "500.00"),
            movimiento("mov-2", TipoMovimiento::Gasto, "120.00"),
            movimiento("mov-3", TipoMovimiento::Gasto, "30.00"),
        ];

        let composicion = calcular_saldo(&cuenta("1000.00"), &movimientos).unwrap();

        assert_eq!(composicion.ingresos.cantidad().to_string(), "500.00");
        assert_eq!(composicion.gastos.cantidad().to_string(), "150.00");
        assert_eq!(composicion.saldo_actual.cantidad().to_string(), "1350.00");
    }

    #[test]
    fn un_ajuste_corrige_la_composicion() {
        let original = movimiento("mov-1", TipoMovimiento::Gasto, "100.00");
        let ajuste = original
            .corregir(IdMovimiento::nuevo("mov-2"), "80.00", &usd(), "2026-10-22")
            .unwrap();

        let composicion = calcular_saldo(&cuenta("1000.00"), &[original, ajuste]).unwrap();

        // El gasto quedó en 80 tras el ajuste (100 - 20), no en 100 ni en 120.
        assert_eq!(composicion.gastos.cantidad().to_string(), "80.00");
        assert_eq!(composicion.saldo_actual.cantidad().to_string(), "920.00");
    }
}
