use crate::cambio::{Moneda, Monto};

use super::{
    Categoria, Cuenta, ErrorMovimiento, IdCategoria, IdCuenta, MovimientoCorregido,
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

/// Un movimiento (ingreso o gasto) de una cuenta, o un ajuste que corrige
/// otro movimiento (`ajusta_a` en `Some`).
///
/// Los movimientos son inmutables (RF-MOV-03): corregir uno no lo cambia,
/// crea un ajuste nuevo con la diferencia entre el monto corregido y el
/// original (ver [`Movimiento::corregir`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    id: IdMovimiento,
    cuenta_id: IdCuenta,
    categoria_id: IdCategoria,
    tipo: TipoMovimiento,
    // Siempre positivo en un movimiento original; puede ser negativo en un
    // ajuste (es una diferencia, no una cantidad cobrada o pagada).
    monto: Monto,
    fecha: String,
    ajusta_a: Option<IdMovimiento>,
}

impl Movimiento {
    /// Registra un movimiento nuevo. Valida que el monto sea positivo y
    /// tenga los decimales de la moneda de la cuenta, que la fecha no sea
    /// futura (comparada con `hoy`, ambas en formato ISO "AAAA-MM-DD"), y
    /// que la categoría sea del mismo tipo que el movimiento.
    pub fn registrar(
        id: IdMovimiento,
        cuenta: &Cuenta,
        categoria: &Categoria,
        tipo: TipoMovimiento,
        monto: &str,
        fecha: &str,
        hoy: &str,
    ) -> Result<Movimiento, ErrorMovimiento> {
        if categoria.tipo() != tipo {
            return Err(ErrorMovimiento::CategoriaTipoIncorrecto {
                nombre: categoria.nombre().to_string(),
                tipo_categoria: categoria.tipo().codigo().to_string(),
                tipo_movimiento: tipo.codigo().to_string(),
            });
        }

        let monto = monto_positivo(monto, cuenta.moneda())?;

        if fecha > hoy {
            return Err(ErrorMovimiento::FechaFutura);
        }

        Ok(Movimiento {
            id,
            cuenta_id: cuenta.id().clone(),
            categoria_id: categoria.id().clone(),
            tipo,
            monto,
            fecha: fecha.to_string(),
            ajusta_a: None,
        })
    }

    /// Corrige `self` (que no debe ser ya un ajuste) a un `nuevo_monto`.
    /// Devuelve un movimiento de ajuste que referencia a `self`, con el
    /// monto igual a la diferencia entre `nuevo_monto` y el monto original
    /// (puede quedar negativo). La fecha del ajuste es `hoy`.
    pub fn corregir(
        &self,
        id: IdMovimiento,
        nuevo_monto: &str,
        moneda: &Moneda,
        hoy: &str,
    ) -> Result<Movimiento, ErrorMovimiento> {
        if self.es_ajuste() {
            return Err(ErrorMovimiento::NoSePuedeCorregirUnAjuste);
        }

        let nuevo_monto = monto_positivo(nuevo_monto, moneda)?;
        let diferencia = nuevo_monto
            .diferencia(&self.monto)
            .map_err(ErrorMovimiento::MontoInvalido)?;

        Ok(Movimiento {
            id,
            cuenta_id: self.cuenta_id.clone(),
            categoria_id: self.categoria_id.clone(),
            tipo: self.tipo,
            monto: diferencia,
            fecha: hoy.to_string(),
            ajusta_a: Some(self.id.clone()),
        })
    }

    /// Reconstruye el movimiento desde su evento.
    pub fn desde_evento(
        evento: &MovimientoRegistrado,
        moneda: &Moneda,
    ) -> Result<Movimiento, ErrorMovimiento> {
        let monto =
            Monto::desde_texto(&evento.monto, moneda).map_err(ErrorMovimiento::MontoInvalido)?;

        Ok(Movimiento {
            id: IdMovimiento::nuevo(&evento.movimiento_id),
            cuenta_id: IdCuenta::nuevo(&evento.cuenta_id),
            categoria_id: IdCategoria::nuevo(&evento.categoria_id),
            tipo: evento.tipo,
            monto,
            fecha: evento.fecha.clone(),
            ajusta_a: evento.ajusta_a.as_deref().map(IdMovimiento::nuevo),
        })
    }

    pub fn evento_registro(&self) -> MovimientoRegistrado {
        MovimientoRegistrado {
            movimiento_id: self.id.valor().to_string(),
            cuenta_id: self.cuenta_id.valor().to_string(),
            categoria_id: self.categoria_id.valor().to_string(),
            tipo: self.tipo,
            monto: self.monto.cantidad().to_string(),
            fecha: self.fecha.clone(),
            ajusta_a: self.ajusta_a.as_ref().map(|id| id.valor().to_string()),
        }
    }

    /// `Some` solo si `self` es un ajuste: marca al movimiento original
    /// como corregido por este.
    pub fn evento_correccion(&self) -> Option<MovimientoCorregido> {
        self.ajusta_a.as_ref().map(|original| MovimientoCorregido {
            movimiento_id: original.valor().to_string(),
            ajuste_id: self.id.valor().to_string(),
        })
    }

    pub fn id(&self) -> &IdMovimiento {
        &self.id
    }

    pub fn cuenta_id(&self) -> &IdCuenta {
        &self.cuenta_id
    }

    pub fn categoria_id(&self) -> &IdCategoria {
        &self.categoria_id
    }

    pub fn tipo(&self) -> TipoMovimiento {
        self.tipo
    }

    pub fn monto(&self) -> &Monto {
        &self.monto
    }

    pub fn fecha(&self) -> &str {
        &self.fecha
    }

    pub fn es_ajuste(&self) -> bool {
        self.ajusta_a.is_some()
    }

    pub fn ajusta_a(&self) -> Option<&IdMovimiento> {
        self.ajusta_a.as_ref()
    }
}

fn monto_positivo(texto: &str, moneda: &Moneda) -> Result<Monto, ErrorMovimiento> {
    let monto = Monto::desde_texto(texto, moneda).map_err(ErrorMovimiento::MontoInvalido)?;
    if monto.cantidad().is_sign_negative() || monto.cantidad().is_zero() {
        return Err(ErrorMovimiento::MontoNoPositivo);
    }
    Ok(monto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::{ErrorMonto, catalogo_de_fabrica};
    use crate::libro::{Cuenta, IdCuenta, TipoCuenta};

    fn usd() -> Moneda {
        catalogo_de_fabrica()
            .into_iter()
            .find(|m| m.codigo() == "USD")
            .unwrap()
    }

    fn cuenta() -> Cuenta {
        Cuenta::crear(
            IdCuenta::nuevo("c-1"),
            "Efectivo",
            TipoCuenta::Efectivo,
            &usd(),
            "0",
        )
        .unwrap()
    }

    fn categoria(tipo: TipoMovimiento) -> Categoria {
        Categoria::crear(IdCategoria::nuevo("cat-1"), "Sueldo", tipo).unwrap()
    }

    fn registrar(
        tipo: TipoMovimiento,
        monto: &str,
        fecha: &str,
        hoy: &str,
    ) -> Result<Movimiento, ErrorMovimiento> {
        Movimiento::registrar(
            IdMovimiento::nuevo("mov-1"),
            &cuenta(),
            &categoria(tipo),
            tipo,
            monto,
            fecha,
            hoy,
        )
    }

    #[test]
    fn registra_un_movimiento_valido() {
        let movimiento =
            registrar(TipoMovimiento::Gasto, "50.00", "2026-10-20", "2026-10-22").unwrap();

        assert_eq!(movimiento.tipo(), TipoMovimiento::Gasto);
        assert_eq!(movimiento.monto().cantidad().to_string(), "50.00");
        assert_eq!(movimiento.fecha(), "2026-10-20");
        assert!(!movimiento.es_ajuste());
    }

    #[test]
    fn rechaza_un_monto_que_no_es_cantidad() {
        let error = registrar(
            TipoMovimiento::Gasto,
            "cincuenta",
            "2026-10-20",
            "2026-10-22",
        )
        .unwrap_err();

        assert_eq!(error.campo(), "monto");
    }

    #[test]
    fn rechaza_un_monto_con_decimales_de_mas() {
        let error =
            registrar(TipoMovimiento::Gasto, "10.005", "2026-10-20", "2026-10-22").unwrap_err();

        assert_eq!(
            error,
            ErrorMovimiento::MontoInvalido(ErrorMonto::DemasiadosDecimales {
                moneda: "USD".to_string(),
                maximo: 2,
            })
        );
        assert_eq!(error.campo(), "monto");
    }

    #[test]
    fn rechaza_un_monto_cero_o_negativo() {
        for monto in ["0", "0.00", "-10.00"] {
            let error =
                registrar(TipoMovimiento::Gasto, monto, "2026-10-20", "2026-10-22").unwrap_err();

            assert_eq!(error, ErrorMovimiento::MontoNoPositivo);
            assert_eq!(error.campo(), "monto");
        }
    }

    #[test]
    fn rechaza_una_fecha_futura() {
        let error =
            registrar(TipoMovimiento::Gasto, "10.00", "2026-10-23", "2026-10-22").unwrap_err();

        assert_eq!(error, ErrorMovimiento::FechaFutura);
        assert_eq!(error.campo(), "fecha");
    }

    #[test]
    fn acepta_la_fecha_de_hoy() {
        assert!(registrar(TipoMovimiento::Gasto, "10.00", "2026-10-22", "2026-10-22").is_ok());
    }

    #[test]
    fn rechaza_una_categoria_de_otro_tipo() {
        let error = Movimiento::registrar(
            IdMovimiento::nuevo("mov-1"),
            &cuenta(),
            &categoria(TipoMovimiento::Ingreso),
            TipoMovimiento::Gasto,
            "10.00",
            "2026-10-20",
            "2026-10-22",
        )
        .unwrap_err();

        assert_eq!(
            error,
            ErrorMovimiento::CategoriaTipoIncorrecto {
                nombre: "Sueldo".to_string(),
                tipo_categoria: "ingreso".to_string(),
                tipo_movimiento: "gasto".to_string(),
            }
        );
        assert_eq!(error.campo(), "categoria_id");
    }

    #[test]
    fn corregir_calcula_el_ajuste_por_diferencia() {
        let original =
            registrar(TipoMovimiento::Gasto, "50.00", "2026-10-20", "2026-10-22").unwrap();

        let ajuste = original
            .corregir(IdMovimiento::nuevo("mov-2"), "70.00", &usd(), "2026-10-22")
            .unwrap();

        assert!(ajuste.es_ajuste());
        assert_eq!(ajuste.ajusta_a(), Some(original.id()));
        assert_eq!(ajuste.monto().cantidad().to_string(), "20.00");
        assert_eq!(ajuste.tipo(), TipoMovimiento::Gasto);
        assert_eq!(ajuste.fecha(), "2026-10-22");
    }

    #[test]
    fn corregir_a_un_monto_menor_da_un_ajuste_negativo() {
        let original = registrar(
            TipoMovimiento::Ingreso,
            "100.00",
            "2026-10-20",
            "2026-10-22",
        )
        .unwrap();

        let ajuste = original
            .corregir(IdMovimiento::nuevo("mov-2"), "80.00", &usd(), "2026-10-22")
            .unwrap();

        assert_eq!(ajuste.monto().cantidad().to_string(), "-20.00");
    }

    #[test]
    fn no_se_puede_corregir_un_ajuste() {
        let original =
            registrar(TipoMovimiento::Gasto, "50.00", "2026-10-20", "2026-10-22").unwrap();
        let ajuste = original
            .corregir(IdMovimiento::nuevo("mov-2"), "70.00", &usd(), "2026-10-22")
            .unwrap();

        let error = ajuste
            .corregir(IdMovimiento::nuevo("mov-3"), "90.00", &usd(), "2026-10-22")
            .unwrap_err();

        assert_eq!(error, ErrorMovimiento::NoSePuedeCorregirUnAjuste);
    }

    #[test]
    fn el_evento_de_correccion_solo_existe_para_un_ajuste() {
        let original =
            registrar(TipoMovimiento::Gasto, "50.00", "2026-10-20", "2026-10-22").unwrap();
        assert_eq!(original.evento_correccion(), None);

        let ajuste = original
            .corregir(IdMovimiento::nuevo("mov-2"), "70.00", &usd(), "2026-10-22")
            .unwrap();

        assert_eq!(
            ajuste.evento_correccion(),
            Some(MovimientoCorregido {
                movimiento_id: "mov-1".to_string(),
                ajuste_id: "mov-2".to_string(),
            })
        );
    }

    #[test]
    fn el_evento_reconstruye_el_mismo_movimiento() {
        let movimiento =
            registrar(TipoMovimiento::Gasto, "50.00", "2026-10-20", "2026-10-22").unwrap();

        let evento = movimiento.evento_registro();
        let reconstruido = Movimiento::desde_evento(&evento, &usd()).unwrap();

        assert_eq!(reconstruido, movimiento);
    }

    #[test]
    fn el_evento_de_un_ajuste_reconstruye_el_ajuste() {
        let original =
            registrar(TipoMovimiento::Gasto, "50.00", "2026-10-20", "2026-10-22").unwrap();
        let ajuste = original
            .corregir(IdMovimiento::nuevo("mov-2"), "30.00", &usd(), "2026-10-22")
            .unwrap();

        let evento = ajuste.evento_registro();
        assert_eq!(evento.ajusta_a.as_deref(), Some("mov-1"));
        assert_eq!(evento.monto, "-20.00");

        let reconstruido = Movimiento::desde_evento(&evento, &usd()).unwrap();
        assert_eq!(reconstruido, ajuste);
    }
}
