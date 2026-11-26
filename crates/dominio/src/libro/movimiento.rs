use rust_decimal::Decimal;

use crate::cambio::Monto;

use super::{
    Categoria, Cuenta, ErrorMovimiento, Fecha, GastoDeGrupoAplicado, IdCategoria, IdCuenta,
    MovimientoRegistrado, TipoMovimiento,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdMovimiento(String);

impl IdMovimiento {
    pub fn nuevo(valor: &str) -> IdMovimiento {
        IdMovimiento(valor.to_string())
    }

    pub fn valor(&self) -> &str {
        &self.0
    }
}

/// Ingreso o gasto de una cuenta. Inmutable: no hay forma de modificarlo (INV-04).
///
/// ```
/// use dominio::cambio::catalogo_de_fabrica;
/// use dominio::libro::*;
///
/// let cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banco", TipoCuenta::Banco, &catalogo_de_fabrica()[1], "100").unwrap();
/// let comida = Categoria::nueva(IdCategoria::nuevo("cat-1"), "Comida", TipoMovimiento::Gasto);
/// let hoy = Fecha::desde_texto("2026-10-20").unwrap();
/// let gasto = Movimiento::registrar(IdMovimiento::nuevo("m-1"), &cuenta, TipoMovimiento::Gasto, "25.5", "2026-10-20", &comida, hoy).unwrap();
/// assert_eq!(gasto.monto().cantidad().to_string(), "25.50");
/// ```
///
/// No compila cambiarle el monto:
///
/// ```compile_fail
/// use dominio::cambio::{Monto, catalogo_de_fabrica};
/// use dominio::libro::*;
///
/// let cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banco", TipoCuenta::Banco, &catalogo_de_fabrica()[1], "100").unwrap();
/// let comida = Categoria::nueva(IdCategoria::nuevo("cat-1"), "Comida", TipoMovimiento::Gasto);
/// let hoy = Fecha::desde_texto("2026-10-20").unwrap();
/// let mut gasto = Movimiento::registrar(IdMovimiento::nuevo("m-1"), &cuenta, TipoMovimiento::Gasto, "25.5", "2026-10-20", &comida, hoy).unwrap();
/// gasto.monto = Monto::cero(cuenta.moneda());
/// ```
///
/// Ni a traves de `monto()`:
///
/// ```compile_fail
/// use dominio::cambio::{Monto, catalogo_de_fabrica};
/// use dominio::libro::*;
///
/// let cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banco", TipoCuenta::Banco, &catalogo_de_fabrica()[1], "100").unwrap();
/// let comida = Categoria::nueva(IdCategoria::nuevo("cat-1"), "Comida", TipoMovimiento::Gasto);
/// let hoy = Fecha::desde_texto("2026-10-20").unwrap();
/// let mut gasto = Movimiento::registrar(IdMovimiento::nuevo("m-1"), &cuenta, TipoMovimiento::Gasto, "25.5", "2026-10-20", &comida, hoy).unwrap();
/// *gasto.monto() = Monto::cero(cuenta.moneda());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    id: IdMovimiento,
    cuenta_id: IdCuenta,
    tipo: TipoMovimiento,
    monto: Monto,
    fecha: Fecha,
    categoria_id: IdCategoria,
}

impl Movimiento {
    /// Reconstruye un gasto aplicado desde un evento de grupo. La categoría
    /// se reserva porque la clasificación viene del gasto compartido, no del
    /// catálogo personal de categorías.
    pub fn desde_gasto_de_grupo(
        evento: &GastoDeGrupoAplicado,
        cuenta: &Cuenta,
    ) -> Result<Movimiento, ErrorMovimiento> {
        let monto = Monto::desde_texto(&evento.monto, cuenta.moneda())
            .map_err(ErrorMovimiento::MontoInvalido)?;
        if monto.cantidad() <= Decimal::ZERO {
            return Err(ErrorMovimiento::MontoNoPositivo);
        }

        Ok(Movimiento {
            id: IdMovimiento::nuevo(&evento.origen_id),
            cuenta_id: IdCuenta::nuevo(&evento.cuenta_id),
            tipo: TipoMovimiento::Gasto,
            monto,
            fecha: Fecha::desde_texto(&evento.fecha)?,
            categoria_id: IdCategoria::nuevo("gasto-de-grupo"),
        })
    }

    /// Valida y registra. El monto va como texto en la moneda de la cuenta.
    pub fn registrar(
        id: IdMovimiento,
        cuenta: &Cuenta,
        tipo: TipoMovimiento,
        monto: &str,
        fecha: &str,
        categoria: &Categoria,
        hoy: Fecha,
    ) -> Result<Movimiento, ErrorMovimiento> {
        let monto =
            Monto::desde_texto(monto, cuenta.moneda()).map_err(ErrorMovimiento::MontoInvalido)?;
        if monto.cantidad() <= Decimal::ZERO {
            return Err(ErrorMovimiento::MontoNoPositivo);
        }

        let fecha = Fecha::desde_texto(fecha)?;
        if fecha > hoy {
            return Err(ErrorMovimiento::FechaFutura);
        }

        if categoria.tipo() != tipo {
            return Err(ErrorMovimiento::CategoriaDeOtroTipo {
                categoria: categoria.nombre().to_string(),
            });
        }

        Ok(Movimiento {
            id,
            cuenta_id: cuenta.id().clone(),
            tipo,
            monto,
            fecha,
            categoria_id: categoria.id().clone(),
        })
    }

    /// Reconstruye desde su evento con la moneda de su cuenta. No revalida:
    /// el evento ya ocurrio.
    pub fn desde_evento(
        evento: &MovimientoRegistrado,
        cuenta: &Cuenta,
    ) -> Result<Movimiento, ErrorMovimiento> {
        Ok(Movimiento {
            id: IdMovimiento::nuevo(&evento.movimiento_id),
            cuenta_id: IdCuenta::nuevo(&evento.cuenta_id),
            tipo: evento.tipo,
            monto: Monto::desde_texto(&evento.monto, cuenta.moneda())
                .map_err(ErrorMovimiento::MontoInvalido)?,
            fecha: Fecha::desde_texto(&evento.fecha)?,
            categoria_id: IdCategoria::nuevo(&evento.categoria_id),
        })
    }

    pub fn evento_registro(&self) -> MovimientoRegistrado {
        MovimientoRegistrado {
            movimiento_id: self.id.valor().to_string(),
            cuenta_id: self.cuenta_id.valor().to_string(),
            // La nota pertenece al evento de registro y será completada
            // por el caso de uso cuando el usuario haya proporcionado una.
            nota: None,
            tipo: self.tipo,
            monto: self.monto.cantidad().to_string(),
            fecha: self.fecha.to_string(),
            categoria_id: self.categoria_id.valor().to_string(),
        }
    }

    pub fn id(&self) -> &IdMovimiento {
        &self.id
    }

    pub fn cuenta_id(&self) -> &IdCuenta {
        &self.cuenta_id
    }

    pub fn tipo(&self) -> TipoMovimiento {
        self.tipo
    }

    pub fn monto(&self) -> &Monto {
        &self.monto
    }

    pub fn fecha(&self) -> Fecha {
        self.fecha
    }

    pub fn categoria_id(&self) -> &IdCategoria {
        &self.categoria_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::{ErrorMonto, Moneda, catalogo_de_fabrica};
    use crate::libro::{TipoCuenta, buscar_moneda};

    fn cuenta_en(moneda: &Moneda) -> Cuenta {
        Cuenta::crear(
            IdCuenta::nuevo("c-1"),
            "Banco",
            TipoCuenta::Banco,
            moneda,
            "100",
        )
        .unwrap()
    }

    fn cuenta_usd() -> Cuenta {
        cuenta_en(&buscar_moneda(&catalogo_de_fabrica(), "USD").unwrap())
    }

    fn comida() -> Categoria {
        Categoria::nueva(IdCategoria::nuevo("cat-g"), "Comida", TipoMovimiento::Gasto)
    }

    fn sueldo() -> Categoria {
        Categoria::nueva(
            IdCategoria::nuevo("cat-i"),
            "Sueldo",
            TipoMovimiento::Ingreso,
        )
    }

    fn hoy() -> Fecha {
        Fecha::desde_texto("2026-10-20").unwrap()
    }

    fn gasto(cuenta: &Cuenta, monto: &str, fecha: &str) -> Result<Movimiento, ErrorMovimiento> {
        Movimiento::registrar(
            IdMovimiento::nuevo("m-1"),
            cuenta,
            TipoMovimiento::Gasto,
            monto,
            fecha,
            &comida(),
            hoy(),
        )
    }

    #[test]
    fn registra_un_gasto_valido() {
        let movimiento = gasto(&cuenta_usd(), "25.5", "2026-10-20").unwrap();

        assert_eq!(movimiento.id().valor(), "m-1");
        assert_eq!(movimiento.cuenta_id().valor(), "c-1");
        assert_eq!(movimiento.tipo(), TipoMovimiento::Gasto);
        assert_eq!(movimiento.monto().cantidad().to_string(), "25.50");
        assert_eq!(movimiento.monto().moneda().codigo(), "USD");
        assert_eq!(movimiento.fecha(), hoy());
        assert_eq!(movimiento.categoria_id().valor(), "cat-g");
    }

    #[test]
    fn rechaza_monto_cero_o_negativo() {
        for monto in ["0", "0.00", "-5"] {
            let error = gasto(&cuenta_usd(), monto, "2026-10-20").unwrap_err();

            assert_eq!(error, ErrorMovimiento::MontoNoPositivo, "{monto}");
            assert_eq!(error.campo(), "monto");
        }
    }

    #[test]
    fn rechaza_un_monto_que_no_es_cantidad() {
        let error = gasto(&cuenta_usd(), "abc", "2026-10-20").unwrap_err();

        assert_eq!(error.campo(), "monto");
        assert_eq!(error.to_string(), "«abc» no es una cantidad válida.");
    }

    #[test]
    fn usa_los_decimales_de_la_moneda_de_la_cuenta() {
        let error = gasto(&cuenta_usd(), "10.005", "2026-10-20").unwrap_err();
        assert_eq!(
            error,
            ErrorMovimiento::MontoInvalido(ErrorMonto::DemasiadosDecimales {
                moneda: "USD".to_string(),
                maximo: 2,
            })
        );

        let sin_decimales = cuenta_en(&Moneda::nueva("JPY", "Yen", "¥", 0).unwrap());
        assert_eq!(
            gasto(&sin_decimales, "10.5", "2026-10-20")
                .unwrap_err()
                .campo(),
            "monto"
        );
        assert_eq!(
            gasto(&sin_decimales, "10", "2026-10-20")
                .unwrap()
                .monto()
                .cantidad()
                .to_string(),
            "10"
        );
    }

    #[test]
    fn acepta_la_fecha_de_hoy_y_anteriores() {
        assert!(gasto(&cuenta_usd(), "1", "2026-10-20").is_ok());
        assert!(gasto(&cuenta_usd(), "1", "2025-01-01").is_ok());
    }

    #[test]
    fn rechaza_una_fecha_futura() {
        let error = gasto(&cuenta_usd(), "1", "2026-10-21").unwrap_err();

        assert_eq!(error, ErrorMovimiento::FechaFutura);
        assert_eq!(error.campo(), "fecha");
    }

    #[test]
    fn rechaza_una_fecha_invalida() {
        let error = gasto(&cuenta_usd(), "1", "20/10/2026").unwrap_err();

        assert_eq!(error.campo(), "fecha");
        assert_eq!(error.to_string(), "«20/10/2026» no es una fecha válida.");
    }

    #[test]
    fn rechaza_una_categoria_de_otro_tipo() {
        let gasto_con_sueldo = Movimiento::registrar(
            IdMovimiento::nuevo("m-1"),
            &cuenta_usd(),
            TipoMovimiento::Gasto,
            "10",
            "2026-10-20",
            &sueldo(),
            hoy(),
        )
        .unwrap_err();
        let ingreso_con_comida = Movimiento::registrar(
            IdMovimiento::nuevo("m-2"),
            &cuenta_usd(),
            TipoMovimiento::Ingreso,
            "10",
            "2026-10-20",
            &comida(),
            hoy(),
        )
        .unwrap_err();

        assert_eq!(
            gasto_con_sueldo,
            ErrorMovimiento::CategoriaDeOtroTipo {
                categoria: "Sueldo".to_string()
            }
        );
        assert_eq!(gasto_con_sueldo.campo(), "categoria");
        assert_eq!(ingreso_con_comida.campo(), "categoria");
    }

    #[test]
    fn el_evento_reconstruye_el_mismo_movimiento() {
        let cuenta = cuenta_usd();
        let movimiento = gasto(&cuenta, "25.5", "2026-10-20").unwrap();

        let evento = movimiento.evento_registro();

        assert_eq!(
            Movimiento::desde_evento(&evento, &cuenta).unwrap(),
            movimiento
        );
    }

    #[test]
    fn el_evento_se_guarda_con_esta_forma_en_json() {
        let evento = gasto(&cuenta_usd(), "25.5", "2026-10-20")
            .unwrap()
            .evento_registro();

        assert_eq!(
            serde_json::to_value(&evento).unwrap(),
            serde_json::json!({
                "movimiento_id": "m-1",
                "cuenta_id": "c-1",
                "tipo": "gasto",
                "monto": "25.50",
                "fecha": "2026-10-20",
                "categoria_id": "cat-g"
            })
        );
    }
}
