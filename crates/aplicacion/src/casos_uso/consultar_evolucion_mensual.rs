use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, Months, NaiveDate};
use rust_decimal::Decimal;

use crate::puertos::{AlmacenEventos, DatosEvento};
use dominio::cambio::{
    ErrorConversion, ErrorMonto, ErrorTasa, Moneda, Monto, Tasa, catalogo_de_fabrica,
    valorar_monto_en_moneda_base,
};
use dominio::libro::{Cuenta, ErrorCuenta, ErrorMovimiento, Fecha, Movimiento, TipoMovimiento};

use super::monedas::MONEDA_BASE_POR_DEFECTO;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasaFaltanteEvolucion {
    pub origen: String,
    pub destino: String,
    pub hasta_fecha: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MesEvolucion {
    pub mes: String,
    pub ingresos: Option<String>,
    pub gastos: Option<String>,
    pub neto: Option<String>,
    pub faltante: Option<TasaFaltanteEvolucion>,
}

#[derive(Debug)]
pub enum ErrorConsultarEvolucionMensual<E> {
    RangoInvalido,
    CuentaNoExiste { cuenta_id: String },
    MonedaNoExiste { codigo: String },
    Fecha(ErrorMovimiento),
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
    Tasa(ErrorTasa),
    Monto(ErrorMonto),
    Conversion(ErrorConversion),
    Desbordamiento,
    Almacen(E),
}

impl<E> ErrorConsultarEvolucionMensual<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::RangoInvalido => Some("desde"),
            Self::CuentaNoExiste { .. } => Some("cuenta_id"),
            _ => None,
        }
    }
}

struct MovimientoMensual {
    id: String,
    fecha: Fecha,
    tipo: TipoMovimiento,
    monto: Decimal,
    moneda: String,
}

#[derive(Default)]
struct AcumuladoMes {
    ingresos: Decimal,
    gastos: Decimal,
    faltante: Option<TasaFaltanteEvolucion>,
}

pub struct ConsultarEvolucionMensual<'a, A: AlmacenEventos> {
    almacen: &'a A,
}

impl<'a, A: AlmacenEventos> ConsultarEvolucionMensual<'a, A> {
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    /// Calcula ingresos, gastos y neto agrupados por mes con una sola lectura
    /// de los eventos. Las correcciones se imputan al mes del movimiento original.
    pub fn ejecutar(
        &self,
        desde: &str,
        hasta: &str,
        cuenta_id: Option<&str>,
    ) -> Result<Vec<MesEvolucion>, ErrorConsultarEvolucionMensual<A::Error>> {
        let desde_fecha = NaiveDate::parse_from_str(desde, "%Y-%m-%d")
            .map_err(|_| ErrorConsultarEvolucionMensual::RangoInvalido)?;
        let hasta_fecha = NaiveDate::parse_from_str(hasta, "%Y-%m-%d")
            .map_err(|_| ErrorConsultarEvolucionMensual::RangoInvalido)?;
        if desde_fecha > hasta_fecha {
            return Err(ErrorConsultarEvolucionMensual::RangoInvalido);
        }

        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorConsultarEvolucionMensual::Almacen)?;
        let mut catalogo = catalogo_de_fabrica();
        let mut codigos_moneda = catalogo
            .iter()
            .map(|moneda| moneda.codigo().to_string())
            .collect::<HashSet<_>>();
        let mut codigo_base = MONEDA_BASE_POR_DEFECTO.to_string();
        let mut cuentas_eventos = Vec::new();
        let mut movimientos = Vec::new();
        let mut grupos = Vec::new();
        let mut correcciones = HashMap::new();
        let mut tasas_registradas = Vec::new();
        let mut tasas_eliminadas = HashSet::new();

        for evento in &eventos {
            match &evento.datos {
                DatosEvento::MonedaCreada(datos) => {
                    if codigos_moneda.insert(datos.codigo.clone()) {
                        catalogo.push(Moneda::desde_evento(datos));
                    }
                }
                DatosEvento::MonedaBaseCambiada(datos) => codigo_base.clone_from(&datos.codigo),
                DatosEvento::CuentaCreada(datos) => cuentas_eventos.push(datos),
                DatosEvento::MovimientoRegistrado(datos) => {
                    movimientos.push((evento.id.as_str(), datos));
                }
                DatosEvento::GastoDeGrupoAplicado(datos) => {
                    grupos.push((evento.id.as_str(), datos))
                }
                DatosEvento::MovimientoCorregido(datos) => {
                    correcciones.insert(datos.movimiento_id.as_str(), datos);
                }
                DatosEvento::TasaRegistrada(datos) => tasas_registradas.push(datos),
                DatosEvento::TasaEliminada(datos) => {
                    tasas_eliminadas.insert(datos.tasa_id.as_str());
                }
                _ => {}
            }
        }

        let moneda_base = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo_base)
            .ok_or_else(|| ErrorConsultarEvolucionMensual::MonedaNoExiste {
                codigo: codigo_base.clone(),
            })?;

        let mut cuentas = HashMap::<String, Cuenta>::new();
        for datos in cuentas_eventos {
            let cuenta = Cuenta::desde_evento(datos, &catalogo)
                .map_err(ErrorConsultarEvolucionMensual::Cuenta)?;
            cuentas.insert(datos.cuenta_id.clone(), cuenta);
        }
        if let Some(id) = cuenta_id
            && !cuentas.contains_key(id)
        {
            return Err(ErrorConsultarEvolucionMensual::CuentaNoExiste {
                cuenta_id: id.to_string(),
            });
        }

        let tasas = tasas_registradas
            .into_iter()
            .filter(|tasa| !tasas_eliminadas.contains(tasa.tasa_id.as_str()))
            .map(|tasa| {
                Tasa::desde_evento(tasa, &catalogo).map_err(ErrorConsultarEvolucionMensual::Tasa)
            })
            .collect::<Result<Vec<_>, _>>()?;

        let mut movimientos_mes = Vec::new();
        for (evento_id, datos) in movimientos {
            let fecha =
                Fecha::desde_texto(&datos.fecha).map_err(ErrorConsultarEvolucionMensual::Fecha)?;
            if fecha.to_string().as_str() < desde || fecha.to_string().as_str() > hasta {
                continue;
            }
            if cuenta_id.is_some_and(|id| id != datos.cuenta_id) {
                continue;
            }
            let cuenta = cuentas.get(&datos.cuenta_id).ok_or_else(|| {
                ErrorConsultarEvolucionMensual::CuentaNoExiste {
                    cuenta_id: datos.cuenta_id.clone(),
                }
            })?;
            let movimiento = Movimiento::desde_evento(datos, cuenta)
                .map_err(ErrorConsultarEvolucionMensual::Movimiento)?;
            let monto = if let Some(correccion) = correcciones.get(datos.movimiento_id.as_str()) {
                dominio::libro::Ajuste::desde_evento(correccion, cuenta)
                    .map_err(ErrorConsultarEvolucionMensual::Movimiento)?
                    .monto_correcto()
                    .cantidad()
            } else {
                movimiento.monto().cantidad()
            };
            movimientos_mes.push(MovimientoMensual {
                id: evento_id.to_string(),
                fecha,
                tipo: movimiento.tipo(),
                monto,
                moneda: cuenta.moneda().codigo().to_string(),
            });
        }

        for (evento_id, datos) in grupos {
            let fecha =
                Fecha::desde_texto(&datos.fecha).map_err(ErrorConsultarEvolucionMensual::Fecha)?;
            let texto_fecha = fecha.to_string();
            if texto_fecha.as_str() < desde || texto_fecha.as_str() > hasta {
                continue;
            }
            if cuenta_id.is_some_and(|id| id != datos.cuenta_id) {
                continue;
            }
            let cuenta = cuentas.get(&datos.cuenta_id).ok_or_else(|| {
                ErrorConsultarEvolucionMensual::CuentaNoExiste {
                    cuenta_id: datos.cuenta_id.clone(),
                }
            })?;
            let movimiento = Movimiento::desde_gasto_de_grupo(datos, cuenta)
                .map_err(ErrorConsultarEvolucionMensual::Movimiento)?;
            movimientos_mes.push(MovimientoMensual {
                id: evento_id.to_string(),
                fecha,
                tipo: TipoMovimiento::Gasto,
                monto: movimiento.monto().cantidad(),
                moneda: cuenta.moneda().codigo().to_string(),
            });
        }

        movimientos_mes.sort_by(|a, b| (&a.fecha, &a.id).cmp(&(&b.fecha, &b.id)));

        let mut acumulados = BTreeMap::<String, AcumuladoMes>::new();
        for movimiento in movimientos_mes {
            let mes = movimiento.fecha.to_string()[..7].to_string();
            let acumulado = acumulados.entry(mes).or_default();
            let moneda = catalogo
                .iter()
                .find(|moneda| moneda.codigo() == movimiento.moneda)
                .ok_or_else(|| ErrorConsultarEvolucionMensual::MonedaNoExiste {
                    codigo: movimiento.moneda.clone(),
                })?;
            let monto = Monto::nuevo(movimiento.monto, moneda)
                .map_err(ErrorConsultarEvolucionMensual::Monto)?;
            match valorar_monto_en_moneda_base(&monto, moneda_base, movimiento.fecha, &tasas) {
                Ok(valor) => match movimiento.tipo {
                    TipoMovimiento::Ingreso => {
                        acumulado.ingresos = sumar(acumulado.ingresos, valor)?;
                    }
                    TipoMovimiento::Gasto => {
                        acumulado.gastos = sumar(acumulado.gastos, valor)?;
                    }
                },
                Err(ErrorConversion::TasaFaltante { origen, destino }) => {
                    if acumulado.faltante.is_none() {
                        acumulado.faltante = Some(TasaFaltanteEvolucion {
                            origen,
                            destino,
                            hasta_fecha: movimiento.fecha.to_string(),
                        });
                    }
                }
                Err(error) => return Err(ErrorConsultarEvolucionMensual::Conversion(error)),
            }
        }

        let meses = meses_en_rango(desde_fecha, hasta_fecha)?;
        for mes in &meses {
            acumulados.entry(mes.clone()).or_default();
        }

        meses
            .into_iter()
            .map(|mes| {
                let acumulado = acumulados.remove(&mes).unwrap_or_default();
                if acumulado.faltante.is_some() {
                    return Ok(MesEvolucion {
                        mes,
                        ingresos: None,
                        gastos: None,
                        neto: None,
                        faltante: acumulado.faltante,
                    });
                }
                // INV-03: se suma con toda la precisión y se redondea una sola
                // vez, al final, a los decimales de la moneda base. El neto sale
                // de los valores ya redondeados, así cuadra con lo que se ve.
                let decimales = moneda_base.decimales();
                let ingresos = acumulado.ingresos.round_dp(decimales);
                let gastos = acumulado.gastos.round_dp(decimales);
                let neto = ingresos
                    .checked_sub(gastos)
                    .ok_or(ErrorConsultarEvolucionMensual::Desbordamiento)?;
                Ok(MesEvolucion {
                    mes,
                    ingresos: Some(ingresos.to_string()),
                    gastos: Some(gastos.to_string()),
                    neto: Some(neto.to_string()),
                    faltante: None,
                })
            })
            .collect()
    }
}

fn sumar<E>(a: Decimal, b: Decimal) -> Result<Decimal, ErrorConsultarEvolucionMensual<E>> {
    a.checked_add(b)
        .ok_or(ErrorConsultarEvolucionMensual::Desbordamiento)
}

fn meses_en_rango<E>(
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<String>, ErrorConsultarEvolucionMensual<E>> {
    let mut mes = NaiveDate::from_ymd_opt(desde.year(), desde.month(), 1)
        .ok_or(ErrorConsultarEvolucionMensual::RangoInvalido)?;
    let ultimo = NaiveDate::from_ymd_opt(hasta.year(), hasta.month(), 1)
        .ok_or(ErrorConsultarEvolucionMensual::RangoInvalido)?;
    let mut resultado = Vec::new();
    while mes <= ultimo {
        resultado.push(mes.format("%Y-%m").to_string());
        mes = mes
            .checked_add_months(Months::new(1))
            .ok_or(ErrorConsultarEvolucionMensual::RangoInvalido)?;
    }
    Ok(resultado)
}

#[allow(dead_code)]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::AlmacenEventosMemoria;
    use crate::puertos::EventoLibro;
    use dominio::libro::{
        CuentaCreada, GastoDeGrupoAplicado, MonedaBaseCambiada, MovimientoCorregido,
        MovimientoRegistrado, TasaRegistrada, TipoCuenta,
    };

    fn evento(id: &str, datos: DatosEvento) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: format!(
                "2026-{:02}-15T10:00:00Z",
                id.bytes().last().unwrap() % 12 + 1
            ),
            dispositivo_origen: "test".to_string(),
            datos,
        }
    }

    fn cuenta(id: &str, moneda: &str) -> EventoLibro {
        evento(
            &format!("cuenta-{id}"),
            DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: id.to_string(),
                nombre: id.to_string(),
                tipo: TipoCuenta::Banco,
                moneda: moneda.to_string(),
                saldo_inicial: "0".to_string(),
            }),
        )
    }

    fn movimiento(id: &str, tipo: TipoMovimiento, monto: &str, fecha: &str) -> EventoLibro {
        movimiento_de_cuenta(id, "c-1", tipo, monto, fecha)
    }

    fn movimiento_de_cuenta(
        id: &str,
        cuenta_id: &str,
        tipo: TipoMovimiento,
        monto: &str,
        fecha: &str,
    ) -> EventoLibro {
        evento(
            &format!("mov-{id}"),
            DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                movimiento_id: id.to_string(),
                cuenta_id: cuenta_id.to_string(),
                tipo,
                monto: monto.to_string(),
                fecha: fecha.to_string(),
                categoria_id: if tipo == TipoMovimiento::Ingreso {
                    "cat-salario".to_string()
                } else {
                    "cat-comida".to_string()
                },
                nota: None,
            }),
        )
    }

    fn consultar(almacen: &AlmacenEventosMemoria, desde: &str, hasta: &str) -> Vec<MesEvolucion> {
        ConsultarEvolucionMensual::nuevo(almacen)
            .ejecutar(desde, hasta, None)
            .unwrap()
    }

    #[test]
    fn calcula_doce_meses_a_mano_con_ajuste_y_parte_grupal() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "USD")).unwrap();
        for mes in 1..=12 {
            if mes == 6 {
                continue;
            }
            almacen
                .guardar(movimiento(
                    &format!("ingreso-{mes}"),
                    TipoMovimiento::Ingreso,
                    "100",
                    &format!("2026-{mes:02}-05"),
                ))
                .unwrap();
            almacen
                .guardar(movimiento(
                    &format!("gasto-{mes}"),
                    TipoMovimiento::Gasto,
                    "30",
                    &format!("2026-{mes:02}-10"),
                ))
                .unwrap();
        }
        almacen
            .guardar(evento(
                "ajuste-4",
                DatosEvento::MovimientoCorregido(MovimientoCorregido {
                    ajuste_id: "ajuste-4".to_string(),
                    cuenta_id: "c-1".to_string(),
                    movimiento_id: "gasto-4".to_string(),
                    monto_correcto: "20".to_string(),
                    diferencia: "10".to_string(),
                    fecha: "2026-04-10".to_string(),
                }),
            ))
            .unwrap();
        almacen
            .guardar(evento(
                "grupo-4",
                DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                    origen_id: "parte-4".to_string(),
                    cuenta_id: "c-1".to_string(),
                    grupo_id: "grupo".to_string(),
                    categoria_id: "cat-otros-gastos".to_string(),
                    grupo_nombre: "Viaje".to_string(),
                    gasto_id: "g-4".to_string(),
                    concepto: "Hotel".to_string(),
                    monto: "5".to_string(),
                    fecha: "2026-04-12".to_string(),
                    con_residuo: false,
                }),
            ))
            .unwrap();

        let meses = consultar(&almacen, "2026-01-01", "2026-12-31");
        assert_eq!(meses.len(), 12);
        assert_eq!(meses[0].ingresos.as_deref(), Some("100.00"));
        assert_eq!(meses[0].gastos.as_deref(), Some("30.00"));
        assert_eq!(meses[0].neto.as_deref(), Some("70.00"));
        assert_eq!(meses[3].ingresos.as_deref(), Some("100.00"));
        assert_eq!(meses[3].gastos.as_deref(), Some("25.00"));
        assert_eq!(meses[3].neto.as_deref(), Some("75.00"));
        assert_eq!(meses[5].mes, "2026-06");
        assert_eq!(meses[5].ingresos.as_deref(), Some("0"));
        assert_eq!(meses[5].gastos.as_deref(), Some("0"));
        assert_eq!(meses[5].neto.as_deref(), Some("0"));
        assert_eq!(meses[11].neto.as_deref(), Some("70.00"));
    }

    #[test]
    fn marca_el_mes_con_tasa_faltante_y_omite_todos_sus_totales() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "EUR")).unwrap();
        almacen
            .guardar(movimiento(
                "ingreso-1",
                TipoMovimiento::Ingreso,
                "10",
                "2026-01-05",
            ))
            .unwrap();
        almacen
            .guardar(movimiento(
                "ingreso-2",
                TipoMovimiento::Ingreso,
                "20",
                "2026-02-05",
            ))
            .unwrap();
        almacen
            .guardar(evento(
                "base",
                DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                    codigo: "USD".to_string(),
                }),
            ))
            .unwrap();

        let meses = consultar(&almacen, "2026-01-01", "2026-02-28");
        assert_eq!(meses[0].mes, "2026-01");
        assert_eq!(meses[0].ingresos, None);
        assert_eq!(
            meses[0].faltante,
            Some(TasaFaltanteEvolucion {
                origen: "EUR".to_string(),
                destino: "USD".to_string(),
                hasta_fecha: "2026-01-05".to_string(),
            })
        );
        assert_eq!(meses[1].ingresos, None);
        assert!(meses[1].faltante.is_some());
    }

    #[test]
    fn valora_cada_movimiento_con_la_tasa_vigente_en_su_fecha() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "EUR")).unwrap();
        almacen
            .guardar(movimiento(
                "ingreso-1",
                TipoMovimiento::Ingreso,
                "10",
                "2026-01-10",
            ))
            .unwrap();
        almacen
            .guardar(movimiento(
                "ingreso-2",
                TipoMovimiento::Ingreso,
                "10",
                "2026-02-20",
            ))
            .unwrap();
        almacen
            .guardar(evento(
                "tasa-1",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "tasa-1".to_string(),
                    origen: "EUR".to_string(),
                    destino: "USD".to_string(),
                    valor: "2".to_string(),
                    fecha: "2026-01-01".to_string(),
                    fuente: "test".to_string(),
                }),
            ))
            .unwrap();
        almacen
            .guardar(evento(
                "tasa-2",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "tasa-2".to_string(),
                    origen: "EUR".to_string(),
                    destino: "USD".to_string(),
                    valor: "3".to_string(),
                    fecha: "2026-02-15".to_string(),
                    fuente: "test".to_string(),
                }),
            ))
            .unwrap();

        let meses = consultar(&almacen, "2026-01-01", "2026-02-28");
        assert_eq!(meses[0].ingresos.as_deref(), Some("20.00"));
        assert_eq!(meses[1].ingresos.as_deref(), Some("30.00"));
    }

    #[test]
    fn redondea_una_vez_a_los_decimales_de_la_moneda_base() {
        // 3 gastos de 0.35 EUR a 1.11 USD: cada uno vale 0.3885 USD. Sumados
        // dan 1.1655, que se redondea una vez a 1.17 (redondear cada uno a
        // 0.39 daría 1.17 también, pero el texto no puede tener 4 decimales).
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "EUR")).unwrap();
        for (i, dia) in ["2026-01-10", "2026-01-11", "2026-01-12"]
            .iter()
            .enumerate()
        {
            almacen
                .guardar(movimiento(
                    &format!("gasto-{i}"),
                    TipoMovimiento::Gasto,
                    "0.35",
                    dia,
                ))
                .unwrap();
        }
        almacen
            .guardar(movimiento(
                "ingreso",
                TipoMovimiento::Ingreso,
                "1.01",
                "2026-01-15",
            ))
            .unwrap();
        almacen
            .guardar(evento(
                "tasa-1",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "tasa-1".to_string(),
                    origen: "EUR".to_string(),
                    destino: "USD".to_string(),
                    valor: "1.11".to_string(),
                    fecha: "2026-01-01".to_string(),
                    fuente: "test".to_string(),
                }),
            ))
            .unwrap();

        let meses = consultar(&almacen, "2026-01-01", "2026-01-31");
        assert_eq!(meses[0].gastos.as_deref(), Some("1.17"));
        // 1.01 EUR * 1.11 = 1.1211 -> 1.12
        assert_eq!(meses[0].ingresos.as_deref(), Some("1.12"));
        assert_eq!(meses[0].neto.as_deref(), Some("-0.05"));
    }

    #[test]
    fn sin_movimientos_devuelve_meses_en_cero_y_ignora_eventos_no_financieros() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "USD")).unwrap();
        almacen
            .guardar(evento(
                "base",
                DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                    codigo: "USD".to_string(),
                }),
            ))
            .unwrap();
        let meses = consultar(&almacen, "2026-01-01", "2026-12-31");
        assert_eq!(meses.len(), 12);
        assert_eq!(meses[0].ingresos.as_deref(), Some("0"));
        assert_eq!(meses[0].gastos.as_deref(), Some("0"));
        assert_eq!(meses[0].neto.as_deref(), Some("0"));
    }

    #[test]
    fn filtra_por_cuenta_y_rechaza_un_rango_invalido() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "USD")).unwrap();
        almacen.guardar(cuenta("c-2", "USD")).unwrap();
        almacen
            .guardar(movimiento(
                "ingreso-1",
                TipoMovimiento::Ingreso,
                "10",
                "2026-01-05",
            ))
            .unwrap();
        almacen
            .guardar(movimiento_de_cuenta(
                "gasto-2",
                "c-2",
                TipoMovimiento::Gasto,
                "7",
                "2026-01-05",
            ))
            .unwrap();
        let filtrado = ConsultarEvolucionMensual::nuevo(&almacen)
            .ejecutar("2026-01-01", "2026-01-31", Some("c-1"))
            .unwrap();
        assert_eq!(filtrado[0].ingresos.as_deref(), Some("10.00"));
        assert_eq!(filtrado[0].gastos.as_deref(), Some("0"));

        let resultado = ConsultarEvolucionMensual::nuevo(&almacen).ejecutar(
            "2026-01-01",
            "2026-01-31",
            Some("inexistente"),
        );
        assert!(matches!(
            resultado,
            Err(ErrorConsultarEvolucionMensual::CuentaNoExiste { .. })
        ));
        let resultado =
            ConsultarEvolucionMensual::nuevo(&almacen).ejecutar("2026-02-01", "2026-01-31", None);
        assert!(matches!(
            resultado,
            Err(ErrorConsultarEvolucionMensual::RangoInvalido)
        ));
    }
}
