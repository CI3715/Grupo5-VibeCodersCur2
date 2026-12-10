use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Datelike, FixedOffset, Months, NaiveDate};
use rust_decimal::Decimal;

use crate::puertos::{AlmacenEventos, DatosEvento, Reloj};

use dominio::cambio::{
    ConversionMoneda, ErrorConversion, ErrorMonto, ErrorTasa, Moneda, Monto, Tasa,
    catalogo_de_fabrica, consolidar_en_moneda_base, seleccionar_tasa_vigente,
};

use dominio::libro::{
    Ajuste, Cuenta, ErrorCuenta, ErrorMovimiento, Fecha, Movimiento, TipoMovimiento, calcular_saldo,
};

use super::monedas::{moneda_base_vigente, monedas_disponibles};

/// Saldo de una cuenta individual en su moneda original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuentaPatrimonio {
    pub nombre: String,
    pub moneda: String,
    pub saldo: String,
}

/// Total acumulado de todas las cuentas
/// expresadas en una misma moneda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtotalPatrimonio {
    pub moneda: String,
    pub total: String,
}

/// Tasa utilizada realmente para consolidar.
///
/// `inversa = true` significa que la tasa almacenada
/// estaba en sentido contrario al que necesitábamos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasaUsadaPatrimonio {
    pub origen: String,
    pub destino: String,
    pub valor: String,
    pub fecha: String,
    pub fuente: String,
    pub inversa: bool,
}

/// Resultado consolidado cuando todas las monedas
/// pudieron convertirse a la moneda base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidadoPatrimonio {
    pub total: String,
    pub tasas_usadas: Vec<TasaUsadaPatrimonio>,
}

/// Par que no pudo convertirse por falta de una tasa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasaFaltantePatrimonio {
    pub origen: String,
    pub destino: String,
    pub hasta_fecha: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposicionInformePatrimonio {
    pub cuenta: String,
    pub moneda: String,
    pub saldo: String,
    pub valor_base: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MesInformePatrimonio {
    pub mes: String,
    pub total: Option<String>,
    pub faltante: Option<TasaFaltantePatrimonio>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposicionMonedaInformePatrimonio {
    pub moneda: String,
    pub total_original: String,
    pub valor_base: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InformePatrimonio {
    pub moneda_base: String,
    pub composicion: Vec<ComposicionInformePatrimonio>,
    pub composicion_moneda: Vec<ComposicionMonedaInformePatrimonio>,
    pub evolucion: Vec<MesInformePatrimonio>,
}

/// Resultado completo de ConsultarPatrimonio.
///
/// Si existe aunque sea una tasa faltante,
/// `consolidado` será None.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoPatrimonio {
    pub moneda_base: String,
    pub cuentas: Vec<CuentaPatrimonio>,
    pub subtotales: Vec<SubtotalPatrimonio>,
    pub consolidado: ConsolidadoPatrimonio,
    pub faltantes: Vec<TasaFaltantePatrimonio>,
}

/// Errores internos que pueden producirse al
/// reconstruir el patrimonio.
#[derive(Debug)]
pub enum ErrorConsultarPatrimonio<E> {
    /// La fecha solicitada no tiene formato válido.
    FechaConsulta(ErrorMovimiento),

    /// La aplicación no permite consultar una fecha futura.
    FechaFutura,

    RangoInvalido,

    CuentaNoExiste {
        cuenta_id: String,
    },

    /// La fecha entregada por el reloj es inválida.
    FechaActualInvalida {
        texto: String,
    },

    Cuenta(ErrorCuenta),

    Movimiento(ErrorMovimiento),

    Monto(ErrorMonto),

    Tasa(ErrorTasa),

    Conversion(ErrorConversion),

    /// La moneda base guardada ya no existe
    /// en el catálogo disponible.
    MonedaBaseNoExiste {
        codigo: String,
    },

    Almacen(E),
}

impl<E> ErrorConsultarPatrimonio<E> {
    /// La interfaz puede asociar los errores
    /// de fecha al selector correspondiente.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::FechaConsulta(_) | Self::FechaFutura => Some("fecha"),
            Self::RangoInvalido => Some("desde"),
            Self::CuentaNoExiste { .. } => Some("cuenta_id"),

            _ => None,
        }
    }
}

#[derive(Debug)]
struct CambioSaldo {
    fecha: Fecha,
    delta: Decimal,
    orden: String,
}

struct CuentaConCambios {
    cuenta: Cuenta,
    creada: Fecha,
    cambios: Vec<CambioSaldo>,
    siguiente_cambio: usize,
    saldo: Decimal,
}

impl CuentaConCambios {
    fn nuevo(cuenta: Cuenta, creada: Fecha) -> Self {
        let saldo = cuenta.saldo_inicial().cantidad();
        Self {
            cuenta,
            creada,
            cambios: Vec::new(),
            siguiente_cambio: 0,
            saldo,
        }
    }
}

/// Caso de uso encargado de reconstruir el patrimonio
/// del usuario para una fecha determinada.
pub struct ConsultarPatrimonio<'a, A, R>
where
    A: AlmacenEventos,
    R: Reloj,
{
    almacen: &'a A,
    reloj: &'a R,
}

impl<'a, A, R> ConsultarPatrimonio<'a, A, R>
where
    A: AlmacenEventos,
    R: Reloj,
{
    pub fn nuevo(almacen: &'a A, reloj: &'a R) -> Self {
        Self { almacen, reloj }
    }

    /// Calcula la composición a `hasta` y los cierres mensuales del rango
    /// leyendo y clasificando los eventos una sola vez.
    pub fn ejecutar_rango(
        &self,
        desde: &str,
        hasta: &str,
        cuenta_id: Option<&str>,
    ) -> Result<InformePatrimonio, ErrorConsultarPatrimonio<A::Error>> {
        let desde_fecha = NaiveDate::parse_from_str(desde, "%Y-%m-%d")
            .map_err(|_| ErrorConsultarPatrimonio::RangoInvalido)?;
        let hasta_fecha = NaiveDate::parse_from_str(hasta, "%Y-%m-%d")
            .map_err(|_| ErrorConsultarPatrimonio::RangoInvalido)?;
        if desde_fecha > hasta_fecha {
            return Err(ErrorConsultarPatrimonio::RangoInvalido);
        }

        let texto_hoy = self.reloj.hoy();
        let hoy = Fecha::desde_texto(&texto_hoy)
            .map_err(|_| ErrorConsultarPatrimonio::FechaActualInvalida { texto: texto_hoy })?;
        let hasta_fecha_dominio =
            Fecha::desde_texto(hasta).map_err(ErrorConsultarPatrimonio::FechaConsulta)?;
        if hasta_fecha_dominio > hoy {
            return Err(ErrorConsultarPatrimonio::FechaFutura);
        }

        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorConsultarPatrimonio::Almacen)?;
        let mut catalogo = catalogo_de_fabrica();
        let mut codigo_base = "USD".to_string();
        let mut cuentas_eventos = Vec::new();
        let mut ids_cuentas = HashSet::new();
        let mut movimientos_eventos = Vec::new();
        let mut gastos_grupales_eventos = Vec::new();
        let mut ajustes_eventos = Vec::new();
        let mut tasas_eventos = Vec::new();
        let mut tasas_eliminadas = HashSet::new();

        for evento in &eventos {
            match &evento.datos {
                DatosEvento::MonedaCreada(datos)
                    if !catalogo
                        .iter()
                        .any(|moneda| moneda.codigo() == datos.codigo) =>
                {
                    catalogo.push(Moneda::desde_evento(datos));
                }
                DatosEvento::MonedaBaseCambiada(datos) => codigo_base = datos.codigo.clone(),
                DatosEvento::CuentaCreada(datos) => {
                    ids_cuentas.insert(datos.cuenta_id.as_str());
                    cuentas_eventos.push((evento, datos));
                }
                DatosEvento::MovimientoRegistrado(datos) => {
                    movimientos_eventos.push((evento, datos));
                }
                DatosEvento::GastoDeGrupoAplicado(datos) => {
                    gastos_grupales_eventos.push((evento, datos));
                }
                DatosEvento::MovimientoCorregido(datos) => ajustes_eventos.push((evento, datos)),
                DatosEvento::TasaRegistrada(datos) => tasas_eventos.push(datos),
                DatosEvento::TasaEliminada(datos) => {
                    tasas_eliminadas.insert(datos.tasa_id.as_str());
                }
                _ => {}
            }
        }

        let moneda_base = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo_base)
            .cloned()
            .ok_or_else(|| ErrorConsultarPatrimonio::MonedaBaseNoExiste {
                codigo: codigo_base.clone(),
            })?;

        let mut cuentas = HashMap::<String, CuentaConCambios>::new();
        for (evento, datos) in cuentas_eventos {
            if cuenta_id.is_some_and(|id| id != datos.cuenta_id) {
                continue;
            }
            let creada = fecha_desde_momento(&evento.momento)
                .map_err(ErrorConsultarPatrimonio::Movimiento)?;
            let cuenta =
                Cuenta::desde_evento(datos, &catalogo).map_err(ErrorConsultarPatrimonio::Cuenta)?;
            cuentas.insert(
                datos.cuenta_id.clone(),
                CuentaConCambios::nuevo(cuenta, creada),
            );
        }
        if let Some(id) = cuenta_id
            && !ids_cuentas.contains(id)
        {
            return Err(ErrorConsultarPatrimonio::CuentaNoExiste {
                cuenta_id: id.to_string(),
            });
        }

        for (evento, datos) in movimientos_eventos {
            let Some(historial) = cuentas.get_mut(&datos.cuenta_id) else {
                continue;
            };
            let movimiento = Movimiento::desde_evento(datos, &historial.cuenta)
                .map_err(ErrorConsultarPatrimonio::Movimiento)?;
            let cantidad = movimiento.monto().cantidad();
            let delta = match movimiento.tipo() {
                TipoMovimiento::Ingreso => cantidad,
                TipoMovimiento::Gasto => Decimal::ZERO
                    .checked_sub(cantidad)
                    .ok_or(ErrorConsultarPatrimonio::Monto(ErrorMonto::Desbordamiento))?,
            };
            historial.cambios.push(CambioSaldo {
                fecha: movimiento.fecha(),
                delta,
                orden: evento.id.clone(),
            });
        }

        for (evento, datos) in gastos_grupales_eventos {
            let Some(historial) = cuentas.get_mut(&datos.cuenta_id) else {
                continue;
            };
            let movimiento = Movimiento::desde_gasto_de_grupo(datos, &historial.cuenta)
                .map_err(ErrorConsultarPatrimonio::Movimiento)?;
            let delta = Decimal::ZERO
                .checked_sub(movimiento.monto().cantidad())
                .ok_or(ErrorConsultarPatrimonio::Monto(ErrorMonto::Desbordamiento))?;
            historial.cambios.push(CambioSaldo {
                fecha: movimiento.fecha(),
                delta,
                orden: evento.id.clone(),
            });
        }

        for (_, datos) in ajustes_eventos {
            let Some(historial) = cuentas.get_mut(&datos.cuenta_id) else {
                continue;
            };
            let ajuste = Ajuste::desde_evento(datos, &historial.cuenta)
                .map_err(ErrorConsultarPatrimonio::Movimiento)?;
            historial.cambios.push(CambioSaldo {
                fecha: ajuste.fecha(),
                delta: ajuste.diferencia().cantidad(),
                orden: datos.ajuste_id.clone(),
            });
        }

        for historial in cuentas.values_mut() {
            historial
                .cambios
                .sort_by(|a, b| (&a.fecha, &a.orden).cmp(&(&b.fecha, &b.orden)));
        }

        let tasas = tasas_eventos
            .into_iter()
            .filter(|tasa| !tasas_eliminadas.contains(tasa.tasa_id.as_str()))
            .map(|tasa| Tasa::desde_evento(tasa, &catalogo).map_err(ErrorConsultarPatrimonio::Tasa))
            .collect::<Result<Vec<_>, _>>()?;
        let cierres = cierres_mensuales(desde_fecha, hasta_fecha)?;
        let mut evolucion = Vec::with_capacity(cierres.len());
        let mut composicion = Vec::new();
        let mut composicion_moneda = Vec::new();

        for (indice_cierre, (mes, fecha_cierre)) in cierres.iter().enumerate() {
            let mut subtotales = BTreeMap::<String, Decimal>::new();
            let mut composicion_cierre = Vec::new();

            for historial in cuentas.values_mut() {
                if historial.creada > *fecha_cierre {
                    continue;
                }
                while historial
                    .cambios
                    .get(historial.siguiente_cambio)
                    .is_some_and(|cambio| cambio.fecha <= *fecha_cierre)
                {
                    let cambio = &historial.cambios[historial.siguiente_cambio];
                    historial.saldo = historial
                        .saldo
                        .checked_add(cambio.delta)
                        .ok_or(ErrorConsultarPatrimonio::Monto(ErrorMonto::Desbordamiento))?;
                    historial.siguiente_cambio += 1;
                }

                let codigo_moneda = historial.cuenta.moneda().codigo().to_string();
                let subtotal = subtotales.entry(codigo_moneda.clone()).or_default();
                *subtotal = subtotal
                    .checked_add(historial.saldo)
                    .ok_or(ErrorConsultarPatrimonio::Monto(ErrorMonto::Desbordamiento))?;

                if indice_cierre + 1 == cierres.len() {
                    composicion_cierre.push(ComposicionInformePatrimonio {
                        cuenta: historial.cuenta.nombre().to_string(),
                        moneda: codigo_moneda.clone(),
                        saldo: Monto::nuevo(historial.saldo, historial.cuenta.moneda())
                            .map_err(ErrorConsultarPatrimonio::Monto)?
                            .cantidad()
                            .to_string(),
                        valor_base: consolidar_subtotales(
                            &BTreeMap::from([(codigo_moneda.clone(), historial.saldo)]),
                            &moneda_base,
                            *fecha_cierre,
                            &tasas,
                            &catalogo,
                        )?
                        .0,
                    });
                }
            }

            let (total, faltante) =
                consolidar_subtotales(&subtotales, &moneda_base, *fecha_cierre, &tasas, &catalogo)?;
            evolucion.push(MesInformePatrimonio {
                mes: mes.clone(),
                total,
                faltante,
            });

            if indice_cierre + 1 == cierres.len() {
                composicion = composicion_cierre;

                for (codigo_moneda, total_decimal) in &subtotales {
                    let moneda_obj = catalogo
                        .iter()
                        .find(|m| m.codigo() == codigo_moneda)
                        .ok_or_else(|| {
                            ErrorConsultarPatrimonio::Cuenta(ErrorCuenta::MonedaDesconocida {
                                codigo: codigo_moneda.clone(),
                            })
                        })?;

                    let total_original = Monto::nuevo(*total_decimal, moneda_obj)
                        .map_err(ErrorConsultarPatrimonio::Monto)?
                        .cantidad()
                        .to_string();

                    let valor_base = consolidar_subtotales(
                        &BTreeMap::from([(codigo_moneda.clone(), *total_decimal)]),
                        &moneda_base,
                        *fecha_cierre,
                        &tasas,
                        &catalogo,
                    )?
                    .0;
                    composicion_moneda.push(ComposicionMonedaInformePatrimonio {
                        moneda: codigo_moneda.clone(),
                        total_original,
                        valor_base,
                    });
                }
            }
        }

        composicion.sort_by(|a, b| (&a.cuenta, &a.moneda).cmp(&(&b.cuenta, &b.moneda)));
        Ok(InformePatrimonio {
            moneda_base: moneda_base.codigo().to_string(),
            composicion,
            composicion_moneda,
            evolucion,
        })
    }

    /// Reconstruye cuentas, saldos históricos,
    /// subtotales y consolidado para la fecha indicada.
    pub fn ejecutar(
        &self,
        fecha: &str,
    ) -> Result<ResultadoPatrimonio, ErrorConsultarPatrimonio<A::Error>> {
        // Validamos primero la fecha solicitada.
        let fecha_consulta =
            Fecha::desde_texto(fecha).map_err(ErrorConsultarPatrimonio::FechaConsulta)?;

        // La pantalla permite hoy o fechas pasadas,
        // pero no fechas futuras.
        let texto_hoy = self.reloj.hoy();

        let hoy = Fecha::desde_texto(&texto_hoy)
            .map_err(|_| ErrorConsultarPatrimonio::FechaActualInvalida { texto: texto_hoy })?;

        if fecha_consulta > hoy {
            return Err(ErrorConsultarPatrimonio::FechaFutura);
        }

        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorConsultarPatrimonio::Almacen)?;

        // Este catálogo será fábrica + monedas propias
        // cuando integremos el trabajo de Rojas.
        let catalogo = monedas_disponibles(&eventos);

        // La base actual se obtiene del último
        // MonedaBaseCambiada, o USD por defecto.
        let codigo_base = moneda_base_vigente(&eventos);

        let moneda_base = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo_base)
            .cloned()
            .ok_or_else(|| ErrorConsultarPatrimonio::MonedaBaseNoExiste {
                codigo: codigo_base.clone(),
            })?;

        let mut cuentas_resultado = Vec::new();

        // Conservamos Monto para que los subtotales
        // sigan respetando INV-02.
        let mut subtotales: Vec<(String, Monto)> = Vec::new();

        // -------------------------------------------------
        // 1. Reconstrucción histórica de cada cuenta.
        // -------------------------------------------------
        for evento_cuenta in &eventos {
            let DatosEvento::CuentaCreada(datos_cuenta) = &evento_cuenta.datos else {
                continue;
            };

            // Una cuenta creada después de la fecha
            // consultada todavía no existía ese día.
            let fecha_creacion = fecha_desde_momento(&evento_cuenta.momento)
                .map_err(ErrorConsultarPatrimonio::Movimiento)?;

            if fecha_creacion > fecha_consulta {
                continue;
            }

            let cuenta = Cuenta::desde_evento(datos_cuenta, &catalogo)
                .map_err(ErrorConsultarPatrimonio::Cuenta)?;

            let mut movimientos = Vec::<Movimiento>::new();

            let mut ajustes = Vec::<Ajuste>::new();

            // Solo tomamos movimientos cuya fecha
            // sea <= fecha de consulta.
            for evento in &eventos {
                match &evento.datos {
                    DatosEvento::MovimientoRegistrado(datos)
                        if datos.cuenta_id == cuenta.id().valor() =>
                    {
                        let fecha_movimiento = Fecha::desde_texto(&datos.fecha)
                            .map_err(ErrorConsultarPatrimonio::Movimiento)?;

                        if fecha_movimiento <= fecha_consulta {
                            movimientos.push(
                                Movimiento::desde_evento(datos, &cuenta)
                                    .map_err(ErrorConsultarPatrimonio::Movimiento)?,
                            );
                        }
                    }

                    DatosEvento::GastoDeGrupoAplicado(datos)
                        if datos.cuenta_id == cuenta.id().valor() =>
                    {
                        let fecha_movimiento = Fecha::desde_texto(&datos.fecha)
                            .map_err(ErrorConsultarPatrimonio::Movimiento)?;

                        if fecha_movimiento <= fecha_consulta {
                            movimientos.push(
                                Movimiento::desde_gasto_de_grupo(datos, &cuenta)
                                    .map_err(ErrorConsultarPatrimonio::Movimiento)?,
                            );
                        }
                    }

                    DatosEvento::MovimientoCorregido(datos)
                        if datos.cuenta_id == cuenta.id().valor() =>
                    {
                        let fecha_ajuste = Fecha::desde_texto(&datos.fecha)
                            .map_err(ErrorConsultarPatrimonio::Movimiento)?;

                        if fecha_ajuste <= fecha_consulta {
                            ajustes.push(
                                Ajuste::desde_evento(datos, &cuenta)
                                    .map_err(ErrorConsultarPatrimonio::Movimiento)?,
                            );
                        }
                    }

                    _ => {}
                }
            }

            let composicion = calcular_saldo(&cuenta, &movimientos, &ajustes)
                .map_err(ErrorConsultarPatrimonio::Monto)?;

            let saldo = composicion.saldo;

            cuentas_resultado.push(CuentaPatrimonio {
                nombre: cuenta.nombre().to_string(),
                moneda: cuenta.moneda().codigo().to_string(),
                saldo: saldo.cantidad().to_string(),
            });

            // Agrupamos cuentas de una misma moneda.
            if let Some((_, total)) = subtotales
                .iter_mut()
                .find(|(codigo, _)| codigo == cuenta.moneda().codigo())
            {
                *total = total
                    .sumar(&saldo)
                    .map_err(ErrorConsultarPatrimonio::Monto)?;
            } else {
                subtotales.push((cuenta.moneda().codigo().to_string(), saldo));
            }
        }

        // -------------------------------------------------
        // 2. Reconstrucción de tasas actualmente activas.
        // -------------------------------------------------

        // Una tasa eliminada permanece físicamente
        // en el libro, pero deja de estar disponible.
        let eliminadas: HashSet<String> = eventos
            .iter()
            .filter_map(|evento| match &evento.datos {
                DatosEvento::TasaEliminada(datos) => Some(datos.tasa_id.clone()),

                _ => None,
            })
            .collect();

        // Se conserva el orden original del libro.
        // Este orden permite desempatar tasas
        // registradas para una misma fecha.
        let mut tasas_activas = Vec::<Tasa>::new();

        for evento in &eventos {
            let DatosEvento::TasaRegistrada(datos) = &evento.datos else {
                continue;
            };

            if eliminadas.contains(&datos.tasa_id) {
                continue;
            }

            tasas_activas.push(
                Tasa::desde_evento(datos, &catalogo).map_err(ErrorConsultarPatrimonio::Tasa)?,
            );
        }

        // -------------------------------------------------
        // 3. Elegimos las tasas necesarias.
        // -------------------------------------------------
        let mut conversiones = Vec::<ConversionMoneda>::new();

        let mut tasas_usadas = Vec::<TasaUsadaPatrimonio>::new();

        let mut faltantes = Vec::<TasaFaltantePatrimonio>::new();

        for (codigo, subtotal) in &subtotales {
            // La moneda base no necesita conversión.
            if codigo == moneda_base.codigo() {
                conversiones.push(ConversionMoneda::sin_tasa(subtotal.clone()));

                continue;
            }

            // Primero buscamos EXCLUSIVAMENTE
            // una tasa directa:
            //
            // moneda subtotal -> moneda base
            let directas: Vec<Tasa> = tasas_activas
                .iter()
                .filter(|tasa| {
                    tasa.origen().codigo() == codigo
                        && tasa.destino().codigo() == moneda_base.codigo()
                })
                .cloned()
                .collect();

            if let Some(tasa) = seleccionar_tasa_vigente(&directas, fecha_consulta) {
                let tasa = tasa.clone();

                tasas_usadas.push(tasa_usada(&tasa, false));

                conversiones.push(ConversionMoneda::con_tasa(subtotal.clone(), tasa, false));

                continue;
            }

            // Solo cuando no existe una directa vigente
            // buscamos el sentido contrario:
            //
            // base -> moneda subtotal
            let inversas: Vec<Tasa> = tasas_activas
                .iter()
                .filter(|tasa| {
                    tasa.origen().codigo() == moneda_base.codigo()
                        && tasa.destino().codigo() == codigo
                })
                .cloned()
                .collect();

            if let Some(tasa) = seleccionar_tasa_vigente(&inversas, fecha_consulta) {
                let tasa = tasa.clone();

                tasas_usadas.push(tasa_usada(&tasa, true));

                conversiones.push(ConversionMoneda::con_tasa(subtotal.clone(), tasa, true));

                continue;
            }

            // No calculamos tasas cruzadas por terceras
            // monedas. Si no hay directa ni inversa,
            // simplemente declaramos el par faltante.
            faltantes.push(TasaFaltantePatrimonio {
                origen: codigo.clone(),
                destino: moneda_base.codigo().to_string(),
                hasta_fecha: fecha_consulta.to_string(),
            });
        }

        // -------------------------------------------------
        // 4. Consolidación final.
        // -------------------------------------------------

        let total_parcial = if !conversiones.is_empty() {
            // Todas las monedas pueden convertirse.
            //
            // El dominio suma con precisión completa
            // y redondea UNA sola vez al final.
            consolidar_en_moneda_base(&moneda_base, &conversiones)
                .map_err(ErrorConsultarPatrimonio::Conversion)?
                .cantidad()
                .to_string()
        } else {
            "0.00".to_string()
        };

        let consolidado = ConsolidadoPatrimonio {
            total: total_parcial,
            tasas_usadas,
        };

        let subtotales = subtotales
            .into_iter()
            .map(|(moneda, total)| SubtotalPatrimonio {
                moneda,
                total: total.cantidad().to_string(),
            })
            .collect();

        Ok(ResultadoPatrimonio {
            moneda_base: moneda_base.codigo().to_string(),

            cuentas: cuentas_resultado,

            subtotales,

            consolidado,

            faltantes,
        })
    }
}

fn cierres_mensuales<E>(
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Result<Vec<(String, Fecha)>, ErrorConsultarPatrimonio<E>> {
    let mut mes = NaiveDate::from_ymd_opt(desde.year(), desde.month(), 1)
        .ok_or(ErrorConsultarPatrimonio::RangoInvalido)?;
    let ultimo_mes = NaiveDate::from_ymd_opt(hasta.year(), hasta.month(), 1)
        .ok_or(ErrorConsultarPatrimonio::RangoInvalido)?;
    let mut cierres = Vec::new();

    while mes <= ultimo_mes {
        let siguiente = mes
            .checked_add_months(Months::new(1))
            .ok_or(ErrorConsultarPatrimonio::RangoInvalido)?;
        let cierre_mes = siguiente
            .pred_opt()
            .ok_or(ErrorConsultarPatrimonio::RangoInvalido)?;
        let cierre = cierre_mes.min(hasta);
        let fecha = Fecha::desde_texto(&cierre.to_string())
            .map_err(ErrorConsultarPatrimonio::FechaConsulta)?;
        cierres.push((mes.format("%Y-%m").to_string(), fecha));
        mes = siguiente;
    }

    Ok(cierres)
}

fn consolidar_subtotales<E>(
    subtotales: &BTreeMap<String, Decimal>,
    moneda_base: &Moneda,
    fecha: Fecha,
    tasas: &[Tasa],
    catalogo: &[Moneda],
) -> Result<(Option<String>, Option<TasaFaltantePatrimonio>), ErrorConsultarPatrimonio<E>> {
    let mut conversiones = Vec::new();
    let mut faltante = None;

    for (codigo, total) in subtotales {
        let moneda = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo)
            .cloned()
            .ok_or_else(|| {
                ErrorConsultarPatrimonio::Cuenta(ErrorCuenta::MonedaDesconocida {
                    codigo: codigo.clone(),
                })
            })?;
        let monto = Monto::nuevo(*total, &moneda).map_err(ErrorConsultarPatrimonio::Monto)?;

        if codigo == moneda_base.codigo() {
            conversiones.push(ConversionMoneda::sin_tasa(monto));
            continue;
        }

        let directas: Vec<Tasa> = tasas
            .iter()
            .filter(|tasa| {
                tasa.origen().codigo() == codigo && tasa.destino().codigo() == moneda_base.codigo()
            })
            .cloned()
            .collect();
        if let Some(tasa) = seleccionar_tasa_vigente(&directas, fecha) {
            conversiones.push(ConversionMoneda::con_tasa(monto, tasa.clone(), false));
            continue;
        }

        let inversas: Vec<Tasa> = tasas
            .iter()
            .filter(|tasa| {
                tasa.origen().codigo() == moneda_base.codigo() && tasa.destino().codigo() == codigo
            })
            .cloned()
            .collect();
        if let Some(tasa) = seleccionar_tasa_vigente(&inversas, fecha) {
            conversiones.push(ConversionMoneda::con_tasa(monto, tasa.clone(), true));
            continue;
        }

        if faltante.is_none() {
            faltante = Some(TasaFaltantePatrimonio {
                origen: codigo.clone(),
                destino: moneda_base.codigo().to_string(),
                hasta_fecha: fecha.to_string(),
            });
        }
    }

    if faltante.is_some() {
        return Ok((None, faltante));
    }

    let total = if conversiones.is_empty() {
        Monto::cero(moneda_base)
    } else {
        consolidar_en_moneda_base(moneda_base, &conversiones)
            .map_err(ErrorConsultarPatrimonio::Conversion)?
    };
    Ok((Some(total.cantidad().to_string()), None))
}

/// Extrae la parte AAAA-MM-DD del momento
/// almacenado en EventoLibro.
///
/// CuentaCreada no tiene una fecha propia, por lo que
/// utilizamos la fecha de registro del evento para saber
/// si la cuenta ya existía en la fecha consultada.
fn fecha_desde_momento(momento: &str) -> Result<Fecha, ErrorMovimiento> {
    if let Ok(instante) = DateTime::parse_from_rfc3339(momento) {
        let zona_venezuela =
            FixedOffset::west_opt(4 * 60 * 60).expect("UTC-04:00 es un desfase horario válido");
        let fecha_venezuela = instante
            .with_timezone(&zona_venezuela)
            .date_naive()
            .to_string();
        return Fecha::desde_texto(&fecha_venezuela);
    }

    let fecha = momento.get(0..10).unwrap_or(momento);

    Fecha::desde_texto(fecha)
}

/// Convierte una Tasa de dominio al formato
/// que necesita la pantalla de patrimonio.
fn tasa_usada(tasa: &Tasa, inversa: bool) -> TasaUsadaPatrimonio {
    TasaUsadaPatrimonio {
        origen: tasa.origen().codigo().to_string(),

        destino: tasa.destino().codigo().to_string(),

        valor: tasa.valor().to_string(),

        fecha: tasa.fecha().to_string(),

        fuente: tasa.fuente().to_string(),

        inversa,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{AlmacenEventosMemoria, RelojFalso};

    use crate::puertos::{AlmacenEventos, EventoLibro};
    use dominio::libro::{
        CuentaCreada, GastoDeGrupoAplicado, MovimientoCorregido, MovimientoRegistrado,
        TasaRegistrada, TipoCuenta, TipoMovimiento,
    };

    /// Evento sencillo para crear una cuenta
    /// durante las pruebas.
    fn cuenta(
        evento_id: &str,
        cuenta_id: &str,
        nombre: &str,
        moneda: &str,
        saldo: &str,
    ) -> EventoLibro {
        EventoLibro {
            id: evento_id.to_string(),

            momento: "2026-10-15T10:00:00Z".to_string(),

            dispositivo_origen: "test".to_string(),

            datos: DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: cuenta_id.to_string(),

                nombre: nombre.to_string(),

                tipo: TipoCuenta::Banco,

                moneda: moneda.to_string(),

                saldo_inicial: saldo.to_string(),
            }),
        }
    }

    fn tasa(
        evento_id: &str,
        tasa_id: &str,
        origen: &str,
        destino: &str,
        valor: &str,
        fecha: &str,
    ) -> EventoLibro {
        EventoLibro {
            id: evento_id.to_string(),

            momento: "2026-10-23T10:00:00Z".to_string(),

            dispositivo_origen: "test".to_string(),

            datos: DatosEvento::TasaRegistrada(TasaRegistrada {
                tasa_id: tasa_id.to_string(),

                origen: origen.to_string(),

                destino: destino.to_string(),

                valor: valor.to_string(),

                fecha: fecha.to_string(),

                fuente: "BCV".to_string(),
            }),
        }
    }

    #[test]
    fn consolida_utilizando_una_tasa_inversa() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        // Ya tenemos 200 USD.
        almacen
            .guardar(cuenta("e-usd", "c-usd", "Banco", "USD", "200"))
            .unwrap();

        // Además tenemos 88.700 VES.
        almacen
            .guardar(cuenta("e-ves", "c-ves", "Efectivo", "VES", "88700"))
            .unwrap();

        // Solo existe USD -> VES.
        almacen
            .guardar(tasa("e-tasa", "t-1", "USD", "VES", "887", "2026-10-20"))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        // USD es la base por defecto.
        let resultado = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-10-23")
            .unwrap();

        let consolidado = resultado.consolidado;

        // 88.700 / 887 = 100 USD
        // 100 + 200 = 300 USD
        assert_eq!(consolidado.total, "300.00");

        assert_eq!(consolidado.tasas_usadas.len(), 1);

        assert!(consolidado.tasas_usadas[0].inversa);

        assert!(resultado.faltantes.is_empty());
    }

    #[test]
    fn si_falta_una_tasa_el_total_solo_incluye_lo_convertible() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(cuenta("e-usdt", "c-usdt", "Billetera", "USDT", "50"))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let resultado = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-10-23")
            .unwrap();

        // Total parcial (pedido por el profesor): sin tasa de USDT a USD no
        // hay nada que sumar en USD, y el faltante se declara aparte.
        assert_eq!(resultado.consolidado.total, "0.00");
        assert!(resultado.consolidado.tasas_usadas.is_empty());

        assert_eq!(
            resultado.faltantes,
            vec![TasaFaltantePatrimonio {
                origen: "USDT".to_string(),

                destino: "USD".to_string(),

                hasta_fecha: "2026-10-23".to_string(),
            }]
        );
    }

    #[test]
    fn calcula_el_saldo_para_la_fecha_consultada() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(cuenta("e-cuenta", "c-1", "Banco", "USD", "100"))
            .unwrap();

        // Este ingreso ocurre el 20/10.
        almacen
            .guardar(EventoLibro {
                id: "e-mov".to_string(),

                momento: "2026-10-20T12:00:00Z".to_string(),

                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "m-1".to_string(),

                    cuenta_id: "c-1".to_string(),

                    tipo: TipoMovimiento::Ingreso,

                    monto: "50.00".to_string(),

                    fecha: "2026-10-20".to_string(),

                    categoria_id: "cat-salario".to_string(),

                    nota: None,
                }),
            })
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        // Consultamos el día anterior al ingreso.
        let antes = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-10-19")
            .unwrap();

        assert_eq!(antes.cuentas[0].saldo, "100.00");

        // El día 20 el movimiento ya forma
        // parte del patrimonio.
        let despues = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-10-20")
            .unwrap();

        assert_eq!(despues.cuentas[0].saldo, "150.00");
    }

    #[test]
    fn incluye_cuenta_creada_en_venezuela_el_dia_anterior_a_utc() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen
            .guardar(EventoLibro {
                id: "e-cuenta".to_string(),
                momento: "2026-10-30T00:15:00Z".to_string(),
                dispositivo_origen: "test".to_string(),
                datos: DatosEvento::CuentaCreada(CuentaCreada {
                    cuenta_id: "c-1".to_string(),
                    nombre: "Cuenta nocturna".to_string(),
                    tipo: TipoCuenta::Banco,
                    moneda: "USD".to_string(),
                    saldo_inicial: "125.00".to_string(),
                }),
            })
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-10-30T00:15:00Z");
        let resultado = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-10-29")
            .expect("el día local de Venezuela es válido");

        assert_eq!(resultado.cuentas.len(), 1);
        assert_eq!(resultado.cuentas[0].nombre, "Cuenta nocturna");
        assert_eq!(resultado.cuentas[0].saldo, "125.00");
    }

    #[test]
    fn el_desempate_de_tasas_usa_el_orden_determinista_del_libro() {
        let construir = |orden_inverso: bool| {
            let mut almacen = AlmacenEventosMemoria::nuevo();
            almacen
                .guardar(cuenta("cuenta-evento", "c-eur", "Euro", "EUR", "100.00"))
                .unwrap();
            let mut tasa_laptop = tasa("tasa-a", "tasa-laptop", "EUR", "USD", "1.10", "2026-10-23");
            tasa_laptop.momento = "2026-10-23T10:00:00Z".into();
            tasa_laptop.dispositivo_origen = "laptop".into();
            let mut tasa_telefono = tasa(
                "tasa-b",
                "tasa-telefono",
                "EUR",
                "USD",
                "1.20",
                "2026-10-23",
            );
            tasa_telefono.momento = "2026-10-23T10:00:00Z".into();
            tasa_telefono.dispositivo_origen = "telefono".into();
            let tasas = if orden_inverso {
                [tasa_telefono, tasa_laptop]
            } else {
                [tasa_laptop, tasa_telefono]
            };
            for evento in tasas {
                almacen.guardar(evento).unwrap();
            }
            let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");
            ConsultarPatrimonio::nuevo(&almacen, &reloj)
                .ejecutar("2026-10-23")
                .unwrap()
        };

        let laptop_primero = construir(false);
        let telefono_primero = construir(true);

        assert_eq!(laptop_primero, telefono_primero);
        assert_eq!(laptop_primero.consolidado.total, "120.00");
        assert_eq!(laptop_primero.consolidado.tasas_usadas[0].valor, "1.20");
    }

    #[test]
    fn la_proyeccion_acepta_un_ajuste_que_llega_antes_del_original() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen
            .guardar(cuenta("ev-cuenta", "c-1", "Efectivo", "USD", "1000.00"))
            .unwrap();
        almacen
            .guardar(EventoLibro {
                id: "ev-ajuste".into(),
                momento: "2026-10-20T09:00:00Z".into(),
                dispositivo_origen: "telefono".into(),
                datos: DatosEvento::MovimientoCorregido(MovimientoCorregido {
                    ajuste_id: "ajuste-1".into(),
                    cuenta_id: "c-1".into(),
                    movimiento_id: "mov-1".into(),
                    monto_correcto: "80.00".into(),
                    diferencia: "20.00".into(),
                    fecha: "2026-10-20".into(),
                }),
            })
            .unwrap();
        almacen
            .guardar(EventoLibro {
                id: "ev-original".into(),
                momento: "2026-10-20T10:00:00Z".into(),
                dispositivo_origen: "laptop".into(),
                datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "mov-1".into(),
                    cuenta_id: "c-1".into(),
                    tipo: TipoMovimiento::Gasto,
                    monto: "100.00".into(),
                    fecha: "2026-10-20".into(),
                    categoria_id: "cat-comida".into(),
                    nota: None,
                }),
            })
            .unwrap();

        let cuentas = crate::casos_uso::ListarCuentas::nuevo(&almacen)
            .ejecutar()
            .unwrap();
        assert_eq!(cuentas.cuentas[0].saldo, "920.00");

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");
        let patrimonio = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-10-20")
            .unwrap();
        assert_eq!(patrimonio.cuentas[0].saldo, "920.00");
    }

    #[test]
    fn calcula_cierres_de_doce_meses_en_un_recorrido_y_conserva_meses_sin_movimientos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let mut evento_cuenta = cuenta("ev-cuenta", "c-1", "Banco", "USD", "100.00");
        evento_cuenta.momento = "2025-12-15T10:00:00Z".to_string();
        almacen.guardar(evento_cuenta).unwrap();

        for mes in 1..=12 {
            if mes == 6 {
                continue;
            }
            let fecha_ingreso = format!("2026-{mes:02}-05");
            let fecha_gasto = format!("2026-{mes:02}-10");
            for (id, fecha, tipo, monto) in [
                (
                    format!("ingreso-{mes}"),
                    fecha_ingreso,
                    TipoMovimiento::Ingreso,
                    "10.00",
                ),
                (
                    format!("gasto-{mes}"),
                    fecha_gasto,
                    TipoMovimiento::Gasto,
                    "3.00",
                ),
            ] {
                almacen
                    .guardar(EventoLibro {
                        id: format!("ev-{id}"),
                        momento: format!("{fecha}T12:00:00Z"),
                        dispositivo_origen: "test".to_string(),
                        datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                            movimiento_id: id,
                            cuenta_id: "c-1".to_string(),
                            tipo,
                            monto: monto.to_string(),
                            fecha,
                            categoria_id: if tipo == TipoMovimiento::Ingreso {
                                "cat-salario".to_string()
                            } else {
                                "cat-comida".to_string()
                            },
                            nota: None,
                        }),
                    })
                    .unwrap();
            }
            if mes == 4 {
                almacen
                    .guardar(EventoLibro {
                        id: "ev-ajuste-abril".to_string(),
                        momento: "2026-04-11T12:00:00Z".to_string(),
                        dispositivo_origen: "test".to_string(),
                        datos: DatosEvento::MovimientoCorregido(MovimientoCorregido {
                            ajuste_id: "ajuste-abril".to_string(),
                            cuenta_id: "c-1".to_string(),
                            movimiento_id: "gasto-4".to_string(),
                            monto_correcto: "2.00".to_string(),
                            diferencia: "1.00".to_string(),
                            fecha: "2026-04-10".to_string(),
                        }),
                    })
                    .unwrap();
                almacen
                    .guardar(EventoLibro {
                        id: "ev-grupo-abril".to_string(),
                        momento: "2026-04-12T12:00:00Z".to_string(),
                        dispositivo_origen: "test".to_string(),
                        datos: DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                            origen_id: "parte-abril".to_string(),
                            cuenta_id: "c-1".to_string(),
                            grupo_id: "grupo-1".to_string(),
                            categoria_id: "cat-comida".to_string(),
                            grupo_nombre: "Viaje".to_string(),
                            gasto_id: "gasto-grupo-abril".to_string(),
                            concepto: "Hospedaje".to_string(),
                            monto: "4.00".to_string(),
                            fecha: "2026-04-12".to_string(),
                            con_residuo: false,
                        }),
                    })
                    .unwrap();
            }
        }

        let reloj = RelojFalso::nuevo("2027-01-15T12:00:00Z");
        let informe = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar_rango("2026-01-01", "2026-12-31", None)
            .unwrap();

        assert_eq!(informe.evolucion.len(), 12);
        assert_eq!(informe.evolucion[0].total.as_deref(), Some("107.00"));
        assert_eq!(informe.evolucion[3].total.as_deref(), Some("125.00"));
        assert_eq!(informe.evolucion[5].mes, "2026-06");
        assert_eq!(informe.evolucion[5].total.as_deref(), Some("132.00"));
        assert_eq!(informe.evolucion[11].total.as_deref(), Some("174.00"));
        assert_eq!(informe.composicion[0].saldo, "174.00");
        assert_eq!(informe.composicion[0].valor_base.as_deref(), Some("174.00"));
    }

    #[test]
    fn marca_el_mes_y_la_composicion_cuando_falta_tasa() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let mut evento_cuenta = cuenta("ev-eur", "c-eur", "Euro", "EUR", "25.00");
        evento_cuenta.momento = "2025-12-15T10:00:00Z".to_string();
        almacen.guardar(evento_cuenta).unwrap();

        let reloj = RelojFalso::nuevo("2027-01-15T12:00:00Z");
        let informe = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar_rango("2026-01-01", "2026-01-31", None)
            .unwrap();

        assert_eq!(informe.evolucion[0].total, None);
        assert_eq!(
            informe.evolucion[0].faltante,
            Some(TasaFaltantePatrimonio {
                origen: "EUR".to_string(),
                destino: "USD".to_string(),
                hasta_fecha: "2026-01-31".to_string(),
            })
        );
        assert_eq!(informe.composicion[0].valor_base, None);
    }

    #[test]
    fn usa_la_tasa_historica_vigente_en_cada_cierre_mensual() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let mut evento_cuenta = cuenta("ev-eur", "c-eur", "Euro", "EUR", "10.00");
        evento_cuenta.momento = "2025-12-15T10:00:00Z".to_string();
        almacen.guardar(evento_cuenta).unwrap();
        almacen
            .guardar(tasa(
                "ev-tasa-enero",
                "tasa-enero",
                "EUR",
                "USD",
                "2.00",
                "2026-01-01",
            ))
            .unwrap();
        almacen
            .guardar(tasa(
                "ev-tasa-febrero",
                "tasa-febrero",
                "EUR",
                "USD",
                "3.00",
                "2026-02-01",
            ))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-03-15T12:00:00Z");
        let informe = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar_rango("2026-01-01", "2026-02-28", None)
            .unwrap();

        assert_eq!(informe.evolucion[0].total.as_deref(), Some("20.00"));
        assert_eq!(informe.evolucion[1].total.as_deref(), Some("30.00"));
        assert_eq!(informe.composicion[0].valor_base.as_deref(), Some("30.00"));
    }

    #[test]
    fn composicion_por_moneda_suma_las_cuentas_de_cada_moneda() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for (ev, id, nombre, moneda, saldo) in [
            ("ev-usd-1", "c-usd-1", "Corriente", "USD", "100.00"),
            ("ev-usd-2", "c-usd-2", "Ahorros", "USD", "50.50"),
            ("ev-eur", "c-eur", "Euro", "EUR", "10.00"),
            ("ev-ves", "c-ves", "Bolivares", "VES", "400.00"),
        ] {
            let mut evento = cuenta(ev, id, nombre, moneda, saldo);
            evento.momento = "2025-12-15T10:00:00Z".to_string();
            almacen.guardar(evento).unwrap();
        }
        almacen
            .guardar(tasa(
                "ev-tasa-eur",
                "tasa-eur",
                "EUR",
                "USD",
                "2.00",
                "2026-01-01",
            ))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-02-15T12:00:00Z");
        let informe = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar_rango("2026-01-01", "2026-01-31", None)
            .unwrap();

        // Una fila por moneda, no por cuenta; sin tasa VES→USD no hay valor base.
        assert_eq!(
            informe.composicion_moneda,
            vec![
                ComposicionMonedaInformePatrimonio {
                    moneda: "EUR".to_string(),
                    total_original: "10.00".to_string(),
                    valor_base: Some("20.00".to_string()),
                },
                ComposicionMonedaInformePatrimonio {
                    moneda: "USD".to_string(),
                    total_original: "150.50".to_string(),
                    valor_base: Some("150.50".to_string()),
                },
                ComposicionMonedaInformePatrimonio {
                    moneda: "VES".to_string(),
                    total_original: "400.00".to_string(),
                    valor_base: None,
                },
            ]
        );
    }
}
