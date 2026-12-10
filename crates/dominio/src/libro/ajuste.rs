use rust_decimal::Decimal;

use crate::cambio::{ErrorMonto, Monto};

use super::{
    Cuenta, ErrorMovimiento, Fecha, IdCuenta, IdMovimiento, Movimiento, MovimientoCorregido,
    TipoMovimiento,
};

/// Movimiento que corrige a otro sin tocarlo (INV-04). Guarda su efecto en el
/// saldo con signo: corregir un gasto de 100 a 80 da un ajuste de +20.
///
/// ```compile_fail
/// use dominio::cambio::{Monto, catalogo_de_fabrica};
/// use dominio::libro::*;
///
/// let cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banco", TipoCuenta::Banco, &catalogo_de_fabrica()[1], "100").unwrap();
/// let comida = Categoria::nueva(IdCategoria::nuevo("cat-1"), "Comida", TipoMovimiento::Gasto);
/// let hoy = Fecha::desde_texto("2026-10-20").unwrap();
/// let gasto = Movimiento::registrar(IdMovimiento::nuevo("m-1"), &cuenta, TipoMovimiento::Gasto, "100", "2026-10-20", &comida, hoy).unwrap();
/// let mut ajuste = Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &gasto, &[], "80").unwrap();
/// ajuste.diferencia = Monto::cero(cuenta.moneda());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ajuste {
    id: IdMovimiento,
    cuenta_id: IdCuenta,
    original_id: IdMovimiento,
    monto_correcto: Monto,
    diferencia: Monto,
    fecha: Fecha,
}

impl Ajuste {
    /// Calcula el ajuste que lleva el original a `monto_correcto`, contando los
    /// ajustes anteriores que tenga (se ignoran los de otros movimientos).
    pub fn por_diferencia(
        id: IdMovimiento,
        original: &Movimiento,
        anteriores: &[Ajuste],
        monto_correcto: &str,
    ) -> Result<Ajuste, ErrorMovimiento> {
        let moneda = original.monto().moneda();
        let correcto =
            Monto::desde_texto(monto_correcto, moneda).map_err(ErrorMovimiento::MontoInvalido)?;

        // Una corrección puede llevar el movimiento a cero para
        // compensarlo completamente. Solo los valores negativos se rechazan.
        if correcto.cantidad() < Decimal::ZERO {
            return Err(ErrorMovimiento::MontoNoPositivo);
        }

        let vigente = Self::monto_vigente(original, anteriores)?.cantidad();

        let cambio = correcto
            .cantidad()
            .checked_sub(vigente)
            .ok_or(ErrorMovimiento::MontoInvalido(ErrorMonto::Desbordamiento))?;
        if cambio.is_zero() {
            return Err(ErrorMovimiento::MontoSinCambio);
        }
        // Un gasto mayor baja el saldo; un ingreso mayor lo sube
        let diferencia = Monto::nuevo(en_monto(original.tipo(), cambio), moneda)
            .map_err(ErrorMovimiento::MontoInvalido)?;

        Ok(Ajuste {
            id,
            cuenta_id: original.cuenta_id().clone(),
            original_id: original.id().clone(),
            monto_correcto: correcto,
            diferencia,
            fecha: original.fecha(),
        })
    }

    /// Monto vigente del original: su monto más los ajustes que lo
    /// corrigieron. No depende del orden; se ignoran los de otros movimientos.
    pub fn monto_vigente(
        original: &Movimiento,
        ajustes: &[Ajuste],
    ) -> Result<Monto, ErrorMovimiento> {
        let mut vigente = original.monto().cantidad();
        for ajuste in ajustes.iter().filter(|a| a.original_id == *original.id()) {
            let cambio = en_monto(original.tipo(), ajuste.diferencia.cantidad());
            vigente = sumar(vigente, cambio)?;
        }
        Monto::nuevo(vigente, original.monto().moneda()).map_err(ErrorMovimiento::MontoInvalido)
    }

    /// Reconstruye desde su evento con la moneda de su cuenta. No revalida.
    pub fn desde_evento(
        evento: &MovimientoCorregido,
        cuenta: &Cuenta,
    ) -> Result<Ajuste, ErrorMovimiento> {
        let leer = |texto: &str| {
            Monto::desde_texto(texto, cuenta.moneda()).map_err(ErrorMovimiento::MontoInvalido)
        };

        Ok(Ajuste {
            id: IdMovimiento::nuevo(&evento.ajuste_id),
            cuenta_id: IdCuenta::nuevo(&evento.cuenta_id),
            original_id: IdMovimiento::nuevo(&evento.movimiento_id),
            monto_correcto: leer(&evento.monto_correcto)?,
            diferencia: leer(&evento.diferencia)?,
            fecha: Fecha::desde_texto(&evento.fecha)?,
        })
    }

    pub fn evento_correccion(&self) -> MovimientoCorregido {
        MovimientoCorregido {
            ajuste_id: self.id.valor().to_string(),
            cuenta_id: self.cuenta_id.valor().to_string(),
            movimiento_id: self.original_id.valor().to_string(),
            monto_correcto: self.monto_correcto.cantidad().to_string(),
            diferencia: self.diferencia.cantidad().to_string(),
            fecha: self.fecha.to_string(),
        }
    }

    pub fn id(&self) -> &IdMovimiento {
        &self.id
    }

    pub fn cuenta_id(&self) -> &IdCuenta {
        &self.cuenta_id
    }

    pub fn original_id(&self) -> &IdMovimiento {
        &self.original_id
    }

    pub fn monto_correcto(&self) -> &Monto {
        &self.monto_correcto
    }

    /// Efecto en el saldo, con signo.
    pub fn diferencia(&self) -> &Monto {
        &self.diferencia
    }

    pub fn fecha(&self) -> Fecha {
        self.fecha
    }
}

// Pasa un cambio en el monto del original a efecto en el saldo, y viceversa
fn en_monto(tipo: TipoMovimiento, cantidad: Decimal) -> Decimal {
    match tipo {
        TipoMovimiento::Ingreso => cantidad,
        TipoMovimiento::Gasto => -cantidad,
    }
}

fn sumar(a: Decimal, b: Decimal) -> Result<Decimal, ErrorMovimiento> {
    a.checked_add(b)
        .ok_or(ErrorMovimiento::MontoInvalido(ErrorMonto::Desbordamiento))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::catalogo_de_fabrica;
    use crate::libro::{Categoria, IdCategoria, TipoCuenta, buscar_moneda};

    fn cuenta() -> Cuenta {
        let usd = buscar_moneda(&catalogo_de_fabrica(), "USD").unwrap();
        Cuenta::crear(
            IdCuenta::nuevo("c-1"),
            "Banco",
            TipoCuenta::Banco,
            &usd,
            "1000",
        )
        .unwrap()
    }

    fn movimiento(tipo: TipoMovimiento, monto: &str) -> Movimiento {
        let categoria = Categoria::nueva(IdCategoria::nuevo("cat"), "Varios", tipo);
        Movimiento::registrar(
            IdMovimiento::nuevo("m-1"),
            &cuenta(),
            tipo,
            monto,
            "2026-10-15",
            &categoria,
            Fecha::desde_texto("2026-10-20").unwrap(),
        )
        .unwrap()
    }

    fn corregir(original: &Movimiento, anteriores: &[Ajuste], monto: &str) -> Ajuste {
        let id = format!("a-{}", anteriores.len() + 1);
        Ajuste::por_diferencia(IdMovimiento::nuevo(&id), original, anteriores, monto).unwrap()
    }

    fn texto(monto: &Monto) -> String {
        monto.cantidad().to_string()
    }

    #[test]
    fn el_monto_vigente_suma_las_correcciones_del_original() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");
        assert_eq!(
            texto(&Ajuste::monto_vigente(&gasto, &[]).unwrap()),
            "100.00"
        );
        let primera = corregir(&gasto, &[], "80");
        let segunda = corregir(&gasto, std::slice::from_ref(&primera), "130");
        assert_eq!(
            texto(&Ajuste::monto_vigente(&gasto, &[primera, segunda]).unwrap()),
            "130.00"
        );
    }

    #[test]
    fn bajar_un_gasto_sube_el_saldo() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");

        assert_eq!(texto(corregir(&gasto, &[], "80").diferencia()), "20.00");
        assert_eq!(texto(corregir(&gasto, &[], "130").diferencia()), "-30.00");
    }

    #[test]
    fn subir_un_ingreso_sube_el_saldo() {
        let ingreso = movimiento(TipoMovimiento::Ingreso, "100");

        assert_eq!(texto(corregir(&ingreso, &[], "120").diferencia()), "20.00");
        assert_eq!(texto(corregir(&ingreso, &[], "70").diferencia()), "-30.00");
    }

    #[test]
    fn la_segunda_correccion_parte_del_monto_ya_corregido() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");
        let primera = corregir(&gasto, &[], "80");

        let segunda = corregir(&gasto, std::slice::from_ref(&primera), "90");

        // 100 -> 80 (+20 al saldo) -> 90 (-10 al saldo)
        assert_eq!(texto(segunda.diferencia()), "-10.00");
        assert_eq!(texto(segunda.monto_correcto()), "90.00");
    }

    #[test]
    fn ignora_ajustes_de_otros_movimientos() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");
        let otro = Ajuste {
            original_id: IdMovimiento::nuevo("otro"),
            ..corregir(&gasto, &[], "50")
        };

        assert_eq!(texto(corregir(&gasto, &[otro], "80").diferencia()), "20.00");
    }

    #[test]
    fn referencia_al_original_y_usa_su_cuenta_y_su_fecha() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");

        let ajuste = corregir(&gasto, &[], "80");

        assert_eq!(ajuste.id().valor(), "a-1");
        assert_eq!(ajuste.original_id(), gasto.id());
        assert_eq!(ajuste.cuenta_id(), gasto.cuenta_id());
        assert_eq!(ajuste.fecha(), gasto.fecha());
    }

    #[test]
    fn valida_el_monto_correcto_como_un_movimiento() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");
        let error = |monto: &str| {
            Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &gasto, &[], monto).unwrap_err()
        };

        assert_eq!(error("-5"), ErrorMovimiento::MontoNoPositivo);
        assert_eq!(error("80.005").campo(), "monto");
        assert_eq!(error("abc").campo(), "monto");
    }

    #[test]
    fn permite_corregir_un_movimiento_a_cero() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");

        let ajuste = Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &gasto, &[], "0").unwrap();

        assert_eq!(ajuste.monto_correcto().cantidad().to_string(), "0.00");

        // Anular un gasto de 100 devuelve los 100 al saldo.
        assert_eq!(ajuste.diferencia().cantidad().to_string(), "100.00");
    }

    #[test]
    fn rechaza_corregir_al_mismo_monto() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");
        let error =
            Ajuste::por_diferencia(IdMovimiento::nuevo("a-1"), &gasto, &[], "100.00").unwrap_err();

        assert_eq!(error, ErrorMovimiento::MontoSinCambio);
        assert_eq!(error.campo(), "monto");
    }

    #[test]
    fn el_evento_reconstruye_el_mismo_ajuste() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");
        let ajuste = corregir(&gasto, &[], "80");

        let evento = ajuste.evento_correccion();

        assert_eq!(Ajuste::desde_evento(&evento, &cuenta()).unwrap(), ajuste);
    }

    #[test]
    fn el_evento_se_guarda_con_esta_forma_en_json() {
        let gasto = movimiento(TipoMovimiento::Gasto, "100");

        let evento = corregir(&gasto, &[], "130").evento_correccion();

        assert_eq!(
            serde_json::to_value(&evento).unwrap(),
            serde_json::json!({
                "ajuste_id": "a-1",
                "cuenta_id": "c-1",
                "movimiento_id": "m-1",
                "monto_correcto": "130.00",
                "diferencia": "-30.00",
                "fecha": "2026-10-15"
            })
        );
    }
}
