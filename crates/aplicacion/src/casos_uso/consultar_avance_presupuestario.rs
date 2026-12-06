use std::collections::{HashMap, HashSet};
use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};
use dominio::cambio::{
    ErrorConversion, ErrorMonto, ErrorTasa, Monto, Tasa, valorar_monto_en_moneda_base,
};
use dominio::libro::{
    Ajuste, AvisoPresupuesto, Cuenta, ErrorCuenta, ErrorEstadoPresupuesto, ErrorMovimiento,
    EstadoPresupuesto, Fecha, Movimiento, TipoMovimiento, aviso_por_cruce_presupuestario,
    estado_presupuesto, monto_excedido_presupuesto, porcentaje_presupuesto,
};

use super::monedas::{moneda_base_vigente, monedas_disponibles};
use super::proyeccion_categorias::{CategoriaProyectada, proyectar_categorias};
use super::proyeccion_presupuestos::{PresupuestoVigente, proyectar_presupuestos};

const CATEGORIA_OTROS_GASTOS: &str = "cat-otros-gastos";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtotalGasto {
    pub moneda: String,
    pub total: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TasaFaltantePresupuestaria {
    pub movimiento_id: String,
    pub origen: String,
    pub destino: String,
    pub fecha: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Resumen de gastos de una categoría, con tasa faltante explícita.
pub struct GastoPorCategoria {
    pub categoria_id: String,
    pub categoria: String,
    pub padre_id: Option<String>,
    pub moneda_base: String,
    /// `None` si falta la tasa de al menos uno de los gastos de la categoría.
    pub total_en_moneda_base: Option<String>,
    pub subtotales_por_moneda: Vec<SubtotalGasto>,
    pub tasas_faltantes: Vec<TasaFaltantePresupuestaria>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Estado mensual de un presupuesto y el aviso cruzado durante el mes.
pub struct AvancePresupuesto {
    pub categoria_id: String,
    pub categoria: String,
    pub limite: String,
    pub moneda: String,
    pub umbral: String,
    /// `None` si falta una tasa necesaria para valorar algún gasto.
    pub gastado: Option<String>,
    pub porcentaje: Option<String>,
    pub excedido: Option<String>,
    pub estado: Option<EstadoPresupuesto>,
    pub aviso: Option<AvisoPresupuesto>,
    pub tasas_faltantes: Vec<TasaFaltantePresupuestaria>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// Informe mensual, opcionalmente limitado a una cuenta.
pub struct InformeAvancePresupuestario {
    pub mes: String,
    pub moneda_base: String,
    pub gastos_por_categoria: Vec<GastoPorCategoria>,
    pub presupuestos: Vec<AvancePresupuesto>,
}

#[derive(Debug)]
pub enum ErrorConsultarAvance<E> {
    MesInvalido,
    /// `desde`/`hasta` no son fechas AAAA-MM-DD o `desde` es posterior.
    RangoInvalido,
    CuentaNoExiste {
        cuenta_id: String,
    },
    CategoriaNoExiste {
        categoria_id: String,
    },
    ConfiguracionPresupuestoNoExiste {
        categoria_id: String,
    },
    MonedaNoExiste {
        codigo: String,
    },
    DecimalInvalido {
        evento_id: String,
        campo: &'static str,
    },
    Fecha(ErrorMovimiento),
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
    Ajuste(ErrorMovimiento),
    Tasa(ErrorTasa),
    Monto(ErrorMonto),
    Conversion(ErrorConversion),
    EstadoPresupuesto(ErrorEstadoPresupuesto),
    Desbordamiento,
    Almacen(E),
}

impl<E> ErrorConsultarAvance<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::MesInvalido => Some("mes"),
            Self::RangoInvalido => Some("desde"),
            Self::CuentaNoExiste { .. } => Some("cuenta_id"),
            _ => None,
        }
    }
}

/// Reconstruye gastos, tasas históricas, categorías y presupuestos del libro.
pub struct ConsultarAvancePresupuestario<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> ConsultarAvancePresupuestario<'a, A>
where
    A: AlmacenEventos,
{
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    pub fn ejecutar(
        &self,
        mes: &str,
        cuenta_id: Option<&str>,
    ) -> Result<InformeAvancePresupuestario, ErrorConsultarAvance<A::Error>> {
        if !mes_valido(mes) {
            return Err(ErrorConsultarAvance::MesInvalido);
        }
        // Las fechas se comparan como texto AAAA-MM-DD: "-31" cubre cualquier mes.
        self.calcular(
            &format!("{mes}-01"),
            &format!("{mes}-31"),
            Some(mes),
            cuenta_id,
        )
    }

    /// Informe por categoría entre dos fechas (AAAA-MM-DD, ambas incluidas).
    /// Los límites solo se adjuntan si el rango cae dentro de un mismo mes:
    /// un presupuesto es mensual y no se reparte entre meses.
    pub fn ejecutar_rango(
        &self,
        desde: &str,
        hasta: &str,
        cuenta_id: Option<&str>,
    ) -> Result<InformeAvancePresupuestario, ErrorConsultarAvance<A::Error>> {
        let fecha = |texto: &str| NaiveDate::parse_from_str(texto, "%Y-%m-%d").ok();
        match (fecha(desde), fecha(hasta)) {
            (Some(d), Some(h)) if d <= h => {}
            _ => return Err(ErrorConsultarAvance::RangoInvalido),
        }
        let mes = (desde.get(..7) == hasta.get(..7)).then(|| &desde[..7]);
        self.calcular(desde, hasta, mes, cuenta_id)
    }

    fn calcular(
        &self,
        desde: &str,
        hasta: &str,
        mes_presupuestos: Option<&str>,
        cuenta_id: Option<&str>,
    ) -> Result<InformeAvancePresupuestario, ErrorConsultarAvance<A::Error>> {
        let mes = mes_presupuestos.unwrap_or(&desde[..7]);
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorConsultarAvance::Almacen)?;
        let catalogo = monedas_disponibles(&eventos);
        let categorias = proyectar_categorias(&eventos);
        let categorias_por_id: HashMap<String, CategoriaProyectada> = categorias
            .iter()
            .map(|categoria| (categoria.id.clone(), categoria.clone()))
            .collect();
        let codigo_base = moneda_base_vigente(&eventos);
        let moneda_base = catalogo
            .iter()
            .find(|moneda| moneda.codigo() == codigo_base)
            .ok_or_else(|| ErrorConsultarAvance::MonedaNoExiste {
                codigo: codigo_base.clone(),
            })?;

        let presupuestos = mes_presupuestos
            .map(|mes| proyectar_presupuestos(&eventos, mes))
            .unwrap_or_default();
        let cuentas = reconstruir_cuentas(&eventos, &catalogo, cuenta_id)?;
        if let Some(id) = cuenta_id
            && !cuentas.contains_key(id)
        {
            return Err(ErrorConsultarAvance::CuentaNoExiste {
                cuenta_id: id.to_string(),
            });
        }

        let tasas = tasas_activas(&eventos, &catalogo)?;
        let gastos = extraer_gastos::<A::Error>(
            &eventos,
            (desde, hasta),
            cuenta_id,
            &cuentas,
            &catalogo,
            &categorias_por_id,
        )?;

        let mut gastos_categoria: HashMap<String, AcumuladoCategoria> = HashMap::new();
        let mut gastos_presupuesto: HashMap<String, AcumuladoPresupuesto> = HashMap::new();
        let configuraciones_presupuesto = presupuestos
            .iter()
            .map(|(categoria_id, presupuesto)| {
                let limite = parsear_decimal(&presupuesto.limite, categoria_id, "limite")?;
                let umbral = parsear_decimal(&presupuesto.umbral, categoria_id, "umbral")?
                    .checked_mul(Decimal::ONE_HUNDRED)
                    .ok_or(ErrorConsultarAvance::Desbordamiento)?;
                Ok((categoria_id.clone(), (limite, umbral)))
            })
            .collect::<Result<HashMap<_, _>, ErrorConsultarAvance<A::Error>>>()?;

        let mut gastos = gastos;
        gastos.sort_by(|a, b| {
            (&a.fecha, &a.momento, &a.movimiento_id).cmp(&(&b.fecha, &b.momento, &b.movimiento_id))
        });

        for gasto in &gastos {
            let ancestros = ancestros_incluyendo(&gasto.categoria_id, &categorias_por_id)?;
            let monto_gasto = monto(gasto.monto, &gasto.moneda, &catalogo)?;
            let valor_base =
                valorar_monto_en_moneda_base(&monto_gasto, moneda_base, gasto.fecha, &tasas);

            for categoria_id in ancestros {
                let acumulado = gastos_categoria.entry(categoria_id.clone()).or_default();
                let subtotal = acumulado
                    .subtotales
                    .entry(gasto.moneda.clone())
                    .or_insert(Decimal::ZERO);
                *subtotal = sumar(*subtotal, gasto.monto)?;

                match &valor_base {
                    Ok(valor) => acumulado.total_base = sumar(acumulado.total_base, *valor)?,
                    Err(ErrorConversion::TasaFaltante { origen, destino }) => {
                        acumulado.tasas_faltantes.push(TasaFaltantePresupuestaria {
                            movimiento_id: gasto.movimiento_id.clone(),
                            origen: origen.clone(),
                            destino: destino.clone(),
                            fecha: gasto.fecha.to_string(),
                        });
                    }
                    Err(error) => {
                        return Err(ErrorConsultarAvance::Conversion(error.clone()));
                    }
                }

                if let Some(presupuesto) = presupuestos.get(&categoria_id) {
                    let acumulado = gastos_presupuesto.entry(categoria_id.clone()).or_default();
                    match valorar_monto_en_moneda_base(
                        &monto_gasto,
                        buscar_moneda(presupuesto, &catalogo)?,
                        gasto.fecha,
                        &tasas,
                    ) {
                        Ok(valor) => {
                            let (limite, umbral) =
                                configuraciones_presupuesto.get(&categoria_id).ok_or_else(
                                    || ErrorConsultarAvance::ConfiguracionPresupuestoNoExiste {
                                        categoria_id: categoria_id.clone(),
                                    },
                                )?;
                            let estado_anterior =
                                estado_presupuesto(acumulado.total, *limite, *umbral)
                                    .map_err(ErrorConsultarAvance::EstadoPresupuesto)?;
                            acumulado.total = sumar(acumulado.total, valor)?;
                            let estado_posterior =
                                estado_presupuesto(acumulado.total, *limite, *umbral)
                                    .map_err(ErrorConsultarAvance::EstadoPresupuesto)?;
                            let aviso =
                                aviso_por_cruce_presupuestario(estado_anterior, estado_posterior);
                            if aviso != AvisoPresupuesto::Ninguno {
                                acumulado.aviso = aviso;
                            }
                        }
                        Err(ErrorConversion::TasaFaltante { origen, destino }) => {
                            acumulado.tasas_faltantes.push(TasaFaltantePresupuestaria {
                                movimiento_id: gasto.movimiento_id.clone(),
                                origen,
                                destino,
                                fecha: gasto.fecha.to_string(),
                            });
                        }
                        Err(error) => return Err(ErrorConsultarAvance::Conversion(error)),
                    }
                }
            }
        }

        let mut ids_categoria: HashSet<String> = gastos_categoria.keys().cloned().collect();
        ids_categoria.extend(presupuestos.keys().cloned());

        let mut ids_ordenados: Vec<String> = ids_categoria.into_iter().collect();
        ids_ordenados.sort_by(|a, b| {
            let categoria_a = categorias_por_id.get(a.as_str());
            let categoria_b = categorias_por_id.get(b.as_str());
            categoria_a
                .map(|c| (&c.padre_id, &c.nombre, &c.id))
                .cmp(&categoria_b.map(|c| (&c.padre_id, &c.nombre, &c.id)))
        });

        let gastos_por_categoria = ids_ordenados
            .iter()
            .map(|id| {
                let categoria = categoria_requerida(id, &categorias_por_id)?;
                let acumulado = gastos_categoria.get(id).cloned().unwrap_or_default();
                Ok(GastoPorCategoria {
                    categoria_id: id.clone(),
                    categoria: categoria.nombre.clone(),
                    padre_id: categoria.padre_id.clone(),
                    moneda_base: codigo_base.clone(),
                    total_en_moneda_base: acumulado
                        .tasas_faltantes
                        .is_empty()
                        .then(|| acumulado.total_base.to_string()),
                    subtotales_por_moneda: subtotales_ordenados(acumulado.subtotales),
                    tasas_faltantes: acumulado.tasas_faltantes,
                })
            })
            .collect::<Result<Vec<_>, ErrorConsultarAvance<A::Error>>>()?;

        let mut avances = Vec::new();
        for categoria_id in ids_ordenados {
            let Some(presupuesto) = presupuestos.get(&categoria_id) else {
                continue;
            };
            let categoria = categoria_requerida(&categoria_id, &categorias_por_id)?;
            buscar_moneda(presupuesto, &catalogo)?;
            let limite = parsear_decimal(&presupuesto.limite, &categoria_id, "limite")?;
            let umbral = parsear_decimal(&presupuesto.umbral, &categoria_id, "umbral")?;
            let acumulado = gastos_presupuesto
                .get(&categoria_id)
                .cloned()
                .unwrap_or_default();
            let evaluable = acumulado.tasas_faltantes.is_empty();

            let (gastado, porcentaje, excedido, estado, aviso) = if evaluable {
                let umbral_porcentaje = umbral
                    .checked_mul(Decimal::ONE_HUNDRED)
                    .ok_or(ErrorConsultarAvance::Desbordamiento)?;
                let estado = estado_presupuesto(acumulado.total, limite, umbral_porcentaje)
                    .map_err(ErrorConsultarAvance::EstadoPresupuesto)?;
                (
                    Some(acumulado.total.to_string()),
                    Some(
                        porcentaje_presupuesto(acumulado.total, limite)
                            .map_err(ErrorConsultarAvance::EstadoPresupuesto)?
                            .to_string(),
                    ),
                    Some(
                        monto_excedido_presupuesto(acumulado.total, limite)
                            .map_err(ErrorConsultarAvance::EstadoPresupuesto)?
                            .to_string(),
                    ),
                    Some(estado),
                    Some(acumulado.aviso),
                )
            } else {
                (None, None, None, None, None)
            };

            avances.push(AvancePresupuesto {
                categoria_id: categoria_id.clone(),
                categoria: categoria.nombre.clone(),
                limite: limite.to_string(),
                moneda: presupuesto.moneda.clone(),
                umbral: presupuesto.umbral.clone(),
                gastado,
                porcentaje,
                excedido,
                estado,
                aviso,
                tasas_faltantes: acumulado.tasas_faltantes,
            });
        }

        Ok(InformeAvancePresupuestario {
            mes: mes.to_string(),
            moneda_base: codigo_base,
            gastos_por_categoria,
            presupuestos: avances,
        })
    }
}

#[derive(Debug, Clone)]
struct Gasto {
    movimiento_id: String,
    categoria_id: String,
    monto: Decimal,
    moneda: String,
    fecha: Fecha,
    momento: String,
}

#[derive(Debug, Clone, Default)]
struct AcumuladoCategoria {
    total_base: Decimal,
    subtotales: HashMap<String, Decimal>,
    tasas_faltantes: Vec<TasaFaltantePresupuestaria>,
}

#[derive(Debug, Clone)]
struct AcumuladoPresupuesto {
    total: Decimal,
    aviso: AvisoPresupuesto,
    tasas_faltantes: Vec<TasaFaltantePresupuestaria>,
}

impl Default for AcumuladoPresupuesto {
    fn default() -> Self {
        Self {
            total: Decimal::ZERO,
            aviso: AvisoPresupuesto::Ninguno,
            tasas_faltantes: Vec::new(),
        }
    }
}

fn reconstruir_cuentas<E>(
    eventos: &[EventoLibro],
    catalogo: &[dominio::cambio::Moneda],
    cuenta_filtro: Option<&str>,
) -> Result<HashMap<String, Cuenta>, ErrorConsultarAvance<E>> {
    let mut cuentas = HashMap::new();
    for evento in eventos {
        let DatosEvento::CuentaCreada(datos) = &evento.datos else {
            continue;
        };
        if cuenta_filtro.is_some_and(|id| id != datos.cuenta_id) {
            continue;
        }
        let cuenta =
            Cuenta::desde_evento(datos, catalogo).map_err(ErrorConsultarAvance::<E>::Cuenta)?;
        cuentas.insert(datos.cuenta_id.clone(), cuenta);
    }
    Ok(cuentas)
}

fn tasas_activas<E>(
    eventos: &[EventoLibro],
    catalogo: &[dominio::cambio::Moneda],
) -> Result<Vec<Tasa>, ErrorConsultarAvance<E>> {
    let eliminadas: HashSet<&str> = eventos
        .iter()
        .filter_map(|evento| match &evento.datos {
            DatosEvento::TasaEliminada(datos) => Some(datos.tasa_id.as_str()),
            _ => None,
        })
        .collect();

    eventos
        .iter()
        .filter_map(|evento| match &evento.datos {
            DatosEvento::TasaRegistrada(datos) if !eliminadas.contains(datos.tasa_id.as_str()) => {
                Some(Tasa::desde_evento(datos, catalogo).map_err(ErrorConsultarAvance::<E>::Tasa))
            }
            _ => None,
        })
        .collect()
}

fn extraer_gastos<E>(
    eventos: &[EventoLibro],
    (desde, hasta): (&str, &str),
    cuenta_filtro: Option<&str>,
    cuentas: &HashMap<String, Cuenta>,
    catalogo: &[dominio::cambio::Moneda],
    categorias: &HashMap<String, CategoriaProyectada>,
) -> Result<Vec<Gasto>, ErrorConsultarAvance<E>> {
    let mut gastos = Vec::new();
    let mut correcciones: HashMap<&str, &dominio::libro::MovimientoCorregido> = HashMap::new();
    for evento in eventos {
        if let DatosEvento::MovimientoCorregido(datos) = &evento.datos {
            correcciones.insert(&datos.movimiento_id, datos);
        }
    }

    for evento in eventos {
        match &evento.datos {
            DatosEvento::MovimientoRegistrado(datos)
                if datos.tipo == TipoMovimiento::Gasto
                    && cuenta_filtro.is_none_or(|id| id == datos.cuenta_id) =>
            {
                let fecha =
                    Fecha::desde_texto(&datos.fecha).map_err(ErrorConsultarAvance::Fecha)?;
                if datos.fecha.as_str() < desde || datos.fecha.as_str() > hasta {
                    continue;
                }
                let cuenta = cuentas.get(&datos.cuenta_id).ok_or_else(|| {
                    ErrorConsultarAvance::CuentaNoExiste {
                        cuenta_id: datos.cuenta_id.clone(),
                    }
                })?;
                let movimiento = Movimiento::desde_evento(datos, cuenta)
                    .map_err(ErrorConsultarAvance::Movimiento)?;
                let mut monto = movimiento.monto().cantidad();

                if let Some(correccion) = correcciones.get(datos.movimiento_id.as_str()) {
                    let ajuste = Ajuste::desde_evento(correccion, cuenta)
                        .map_err(ErrorConsultarAvance::Ajuste)?;
                    monto = ajuste.monto_correcto().cantidad();
                }

                gastos.push(Gasto {
                    movimiento_id: datos.movimiento_id.clone(),
                    categoria_id: validar_categoria(&datos.categoria_id, categorias)?.to_string(),
                    monto,
                    moneda: cuenta.moneda().codigo().to_string(),
                    fecha,
                    momento: evento.momento.clone(),
                });
            }
            DatosEvento::GastoDeGrupoAplicado(datos)
                if cuenta_filtro.is_none_or(|id| id == datos.cuenta_id) =>
            {
                let fecha =
                    Fecha::desde_texto(&datos.fecha).map_err(ErrorConsultarAvance::Fecha)?;
                if datos.fecha.as_str() < desde || datos.fecha.as_str() > hasta {
                    continue;
                }
                let cuenta = cuentas.get(&datos.cuenta_id).ok_or_else(|| {
                    ErrorConsultarAvance::CuentaNoExiste {
                        cuenta_id: datos.cuenta_id.clone(),
                    }
                })?;
                let movimiento = Movimiento::desde_gasto_de_grupo(datos, cuenta)
                    .map_err(ErrorConsultarAvance::Movimiento)?;
                let categoria_id = if datos.categoria_id.is_empty() {
                    CATEGORIA_OTROS_GASTOS
                } else {
                    datos.categoria_id.as_str()
                };
                let categoria_id = validar_categoria(categoria_id, categorias)?;

                gastos.push(Gasto {
                    movimiento_id: movimiento.id().valor().to_string(),
                    categoria_id: categoria_id.to_string(),
                    monto: movimiento.monto().cantidad(),
                    moneda: cuenta.moneda().codigo().to_string(),
                    fecha,
                    momento: evento.momento.clone(),
                });
            }
            _ => {}
        }
    }

    // Verifica las monedas antes de intentar convertir cada importe.
    for gasto in &gastos {
        if !catalogo
            .iter()
            .any(|moneda| moneda.codigo() == gasto.moneda)
        {
            return Err(ErrorConsultarAvance::MonedaNoExiste {
                codigo: gasto.moneda.clone(),
            });
        }
    }
    Ok(gastos)
}

fn validar_categoria<'a, E>(
    categoria_id: &str,
    categorias: &'a HashMap<String, CategoriaProyectada>,
) -> Result<&'a str, ErrorConsultarAvance<E>> {
    categorias
        .get(categoria_id)
        .map(|categoria| categoria.id.as_str())
        .ok_or_else(|| ErrorConsultarAvance::CategoriaNoExiste {
            categoria_id: categoria_id.to_string(),
        })
}

fn ancestros_incluyendo<E>(
    categoria_id: &str,
    categorias: &HashMap<String, CategoriaProyectada>,
) -> Result<Vec<String>, ErrorConsultarAvance<E>> {
    let mut resultado = Vec::new();
    let mut actual = Some(categoria_id);
    let mut vistos = HashSet::new();
    while let Some(id) = actual {
        if !vistos.insert(id.to_string()) {
            return Err(ErrorConsultarAvance::CategoriaNoExiste {
                categoria_id: id.to_string(),
            });
        }
        let categoria =
            categorias
                .get(id)
                .ok_or_else(|| ErrorConsultarAvance::CategoriaNoExiste {
                    categoria_id: id.to_string(),
                })?;
        if categoria.tipo == TipoMovimiento::Gasto {
            resultado.push(categoria.id.clone());
        }
        actual = categoria.padre_id.as_deref();
    }
    Ok(resultado)
}

fn categoria_requerida<'a, E>(
    id: &str,
    categorias: &'a HashMap<String, CategoriaProyectada>,
) -> Result<&'a CategoriaProyectada, ErrorConsultarAvance<E>> {
    categorias
        .get(id)
        .ok_or_else(|| ErrorConsultarAvance::CategoriaNoExiste {
            categoria_id: id.to_string(),
        })
}

fn buscar_moneda<'a, E>(
    presupuesto: &PresupuestoVigente,
    catalogo: &'a [dominio::cambio::Moneda],
) -> Result<&'a dominio::cambio::Moneda, ErrorConsultarAvance<E>> {
    catalogo
        .iter()
        .find(|moneda| moneda.codigo() == presupuesto.moneda)
        .ok_or_else(|| ErrorConsultarAvance::MonedaNoExiste {
            codigo: presupuesto.moneda.clone(),
        })
}

fn monto<E>(
    cantidad: Decimal,
    codigo_moneda: &str,
    catalogo: &[dominio::cambio::Moneda],
) -> Result<Monto, ErrorConsultarAvance<E>> {
    let moneda = catalogo
        .iter()
        .find(|moneda| moneda.codigo() == codigo_moneda)
        .ok_or_else(|| ErrorConsultarAvance::MonedaNoExiste {
            codigo: codigo_moneda.to_string(),
        })?;
    Monto::nuevo(cantidad, moneda).map_err(ErrorConsultarAvance::Monto)
}

fn parsear_decimal<E>(
    texto: &str,
    evento_id: &str,
    campo: &'static str,
) -> Result<Decimal, ErrorConsultarAvance<E>> {
    Decimal::from_str(texto).map_err(|_| ErrorConsultarAvance::DecimalInvalido {
        evento_id: evento_id.to_string(),
        campo,
    })
}

fn sumar<E>(a: Decimal, b: Decimal) -> Result<Decimal, ErrorConsultarAvance<E>> {
    a.checked_add(b).ok_or(ErrorConsultarAvance::Desbordamiento)
}

fn subtotales_ordenados(subtotales: HashMap<String, Decimal>) -> Vec<SubtotalGasto> {
    let mut resultado: Vec<_> = subtotales
        .into_iter()
        .map(|(moneda, total)| SubtotalGasto {
            moneda,
            total: total.to_string(),
        })
        .collect();
    resultado.sort_by(|a, b| a.moneda.cmp(&b.moneda));
    resultado
}

fn mes_valido(mes: &str) -> bool {
    mes.len() == 7
        && mes.as_bytes()[4] == b'-'
        && NaiveDate::parse_from_str(&format!("{mes}-01"), "%Y-%m-%d").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::AlmacenEventosMemoria;
    use crate::puertos::EventoLibro;
    use dominio::libro::MonedaBaseCambiada;
    use dominio::libro::{
        CategoriaCreada, CuentaCreada, GastoDeGrupoAplicado, MovimientoCorregido,
        MovimientoRegistrado, PresupuestoDefinido, TasaRegistrada, TipoCuenta,
    };

    fn evento(id: &str, datos: DatosEvento) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: format!(
                "2026-11-{:02}T10:00:00Z",
                id.bytes().last().unwrap() % 28 + 1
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

    fn categoria(id: &str, nombre: &str, padre_id: Option<&str>) -> EventoLibro {
        evento(
            &format!("categoria-{id}"),
            DatosEvento::CategoriaCreada(CategoriaCreada {
                categoria_id: id.to_string(),
                nombre: nombre.to_string(),
                tipo: TipoMovimiento::Gasto,
                padre_id: padre_id.map(str::to_string),
            }),
        )
    }

    fn gasto(
        id: &str,
        cuenta_id: &str,
        categoria_id: &str,
        monto: &str,
        fecha: &str,
    ) -> EventoLibro {
        evento(
            &format!("mov-{id}"),
            DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                movimiento_id: id.to_string(),
                cuenta_id: cuenta_id.to_string(),
                tipo: TipoMovimiento::Gasto,
                monto: monto.to_string(),
                fecha: fecha.to_string(),
                categoria_id: categoria_id.to_string(),
                nota: None,
            }),
        )
    }

    fn presupuesto(categoria_id: &str, limite: &str, moneda: &str) -> EventoLibro {
        evento(
            "presupuesto-a",
            DatosEvento::PresupuestoDefinido(PresupuestoDefinido {
                categoria_id: categoria_id.to_string(),
                limite: limite.to_string(),
                moneda: moneda.to_string(),
                umbral: "0.8".to_string(),
                desde_mes: "2026-11".to_string(),
            }),
        )
    }

    fn consultar(
        almacen: &AlmacenEventosMemoria,
        cuenta_id: Option<&str>,
    ) -> InformeAvancePresupuestario {
        ConsultarAvancePresupuestario::nuevo(almacen)
            .ejecutar("2026-11", cuenta_id)
            .unwrap()
    }

    #[test]
    fn el_rango_filtra_por_dia_y_solo_adjunta_limites_dentro_de_un_mes() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-1", "USD"),
            gasto("m-1", "c-1", "cat-alimentacion", "300", "2026-11-02"),
            gasto("m-2", "c-1", "cat-alimentacion", "190", "2026-11-20"),
            gasto("m-3", "c-1", "cat-alimentacion", "50", "2026-12-01"),
            presupuesto("cat-alimentacion", "600", "USD"),
        ] {
            almacen.guardar(e).unwrap();
        }
        let consulta = ConsultarAvancePresupuestario::nuevo(&almacen);

        let mitad = consulta
            .ejecutar_rango("2026-11-01", "2026-11-10", None)
            .unwrap();
        assert_eq!(
            mitad.gastos_por_categoria[0]
                .total_en_moneda_base
                .as_deref(),
            Some("300.00")
        );
        assert_eq!(mitad.presupuestos.len(), 1);

        let dos_meses = consulta
            .ejecutar_rango("2026-11-01", "2026-12-31", None)
            .unwrap();
        assert_eq!(
            dos_meses.gastos_por_categoria[0]
                .total_en_moneda_base
                .as_deref(),
            Some("540.00")
        );
        assert!(dos_meses.presupuestos.is_empty());

        assert!(matches!(
            consulta.ejecutar_rango("2026-11-10", "2026-11-01", None),
            Err(ErrorConsultarAvance::RangoInvalido)
        ));
    }

    #[test]
    fn agrega_subcategorias_y_calcula_estado_aviso_y_exceso() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-1", "USD"),
            categoria("cat-supermercado", "Supermercado", Some("cat-alimentacion")),
            gasto("m-1", "c-1", "cat-alimentacion", "300", "2026-11-02"),
            gasto("m-2", "c-1", "cat-supermercado", "190", "2026-11-04"),
            presupuesto("cat-alimentacion", "600", "USD"),
        ] {
            almacen.guardar(e).unwrap();
        }

        let informe = consultar(&almacen, None);
        let avance = informe
            .presupuestos
            .iter()
            .find(|avance| avance.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(avance.gastado.as_deref(), Some("490.00"));
        assert_eq!(avance.porcentaje.as_deref(), Some("82"));
        assert_eq!(avance.estado, Some(EstadoPresupuesto::CercaDelLimite));
        assert_eq!(avance.aviso, Some(AvisoPresupuesto::CercaDelLimite));

        let categoria_padre = informe
            .gastos_por_categoria
            .iter()
            .find(|categoria| categoria.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(
            categoria_padre.total_en_moneda_base.as_deref(),
            Some("490.00")
        );
    }

    #[test]
    fn tabla_del_ejemplo_calcula_porcentajes_exceso_y_cruces_de_aviso() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        almacen.guardar(cuenta("c-1", "USD")).unwrap();
        almacen
            .guardar(presupuesto("cat-alimentacion", "60000", "USD"))
            .unwrap();

        let casos = [
            (
                "m-1",
                "20000",
                "2026-11-01",
                "20000.00",
                "33",
                EstadoPresupuesto::EnOrden,
                AvisoPresupuesto::Ninguno,
                "0",
            ),
            (
                "m-2",
                "26610",
                "2026-11-02",
                "46610.00",
                "78",
                EstadoPresupuesto::EnOrden,
                AvisoPresupuesto::Ninguno,
                "0",
            ),
            (
                "m-3",
                "5000",
                "2026-11-03",
                "51610.00",
                "86",
                EstadoPresupuesto::CercaDelLimite,
                AvisoPresupuesto::CercaDelLimite,
                "0",
            ),
            (
                "m-4",
                "9000",
                "2026-11-04",
                "60610.00",
                "101",
                EstadoPresupuesto::Excedido,
                AvisoPresupuesto::Excedido,
                "610.00",
            ),
        ];
        let mut gastado = Decimal::ZERO;

        for (id, monto, fecha, gastado_esperado, porcentaje, estado, aviso, excedido) in casos {
            almacen
                .guardar(gasto(id, "c-1", "cat-alimentacion", monto, fecha))
                .unwrap();
            gastado += Decimal::from_str(monto).unwrap();
            let avance = consultar(&almacen, None)
                .presupuestos
                .into_iter()
                .find(|avance| avance.categoria_id == "cat-alimentacion")
                .unwrap();
            assert_eq!(avance.gastado.as_deref(), Some(gastado_esperado));
            assert_eq!(avance.porcentaje.as_deref(), Some(porcentaje));
            assert_eq!(avance.estado, Some(estado));
            assert_eq!(avance.aviso, Some(aviso));
            assert_eq!(avance.excedido.as_deref(), Some(excedido));
        }
    }

    #[test]
    fn el_umbral_se_compara_sin_redondear_el_gastado() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-1", "USD"),
            presupuesto("cat-alimentacion", "60000", "USD"),
            gasto(
                "m-justo",
                "c-1",
                "cat-alimentacion",
                "47999.99",
                "2026-11-01",
            ),
        ] {
            almacen.guardar(e).unwrap();
        }

        let antes = consultar(&almacen, None)
            .presupuestos
            .into_iter()
            .find(|avance| avance.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(antes.porcentaje.as_deref(), Some("80"));
        assert_eq!(antes.estado, Some(EstadoPresupuesto::EnOrden));
        assert_eq!(antes.aviso, Some(AvisoPresupuesto::Ninguno));

        almacen
            .guardar(gasto(
                "m-umbral",
                "c-1",
                "cat-alimentacion",
                "0.01",
                "2026-11-02",
            ))
            .unwrap();
        let en_umbral = consultar(&almacen, None)
            .presupuestos
            .into_iter()
            .find(|avance| avance.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(en_umbral.gastado.as_deref(), Some("48000.00"));
        assert_eq!(en_umbral.estado, Some(EstadoPresupuesto::CercaDelLimite));
        assert_eq!(en_umbral.aviso, Some(AvisoPresupuesto::CercaDelLimite));
    }

    #[test]
    fn ajustes_se_imputan_al_gasto_original_y_se_ignoran_ingresos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-1", "USD"),
            gasto("m-1", "c-1", "cat-alimentacion", "100", "2026-11-02"),
            evento(
                "ajuste-1",
                DatosEvento::MovimientoCorregido(MovimientoCorregido {
                    ajuste_id: "a-1".to_string(),
                    cuenta_id: "c-1".to_string(),
                    movimiento_id: "m-1".to_string(),
                    monto_correcto: "60".to_string(),
                    diferencia: "40".to_string(),
                    fecha: "2026-12-02".to_string(),
                }),
            ),
            evento(
                "ingreso-1",
                DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "i-1".to_string(),
                    cuenta_id: "c-1".to_string(),
                    tipo: TipoMovimiento::Ingreso,
                    monto: "999".to_string(),
                    fecha: "2026-11-02".to_string(),
                    categoria_id: "cat-salario".to_string(),
                    nota: None,
                }),
            ),
        ] {
            almacen.guardar(e).unwrap();
        }

        let informe = consultar(&almacen, None);
        let alimentos = informe
            .gastos_por_categoria
            .iter()
            .find(|categoria| categoria.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(alimentos.total_en_moneda_base.as_deref(), Some("60.00"));
        assert_eq!(
            alimentos.subtotales_por_moneda,
            [SubtotalGasto {
                moneda: "USD".to_string(),
                total: "60.00".to_string(),
            }]
        );
        let diciembre = ConsultarAvancePresupuestario::nuevo(&almacen)
            .ejecutar("2026-12", None)
            .unwrap();
        assert!(
            diciembre
                .gastos_por_categoria
                .iter()
                .all(|categoria| categoria.categoria_id != "cat-alimentacion")
        );
        assert!(
            informe
                .gastos_por_categoria
                .iter()
                .all(|categoria| categoria.categoria_id != "cat-salario")
        );
    }

    #[test]
    fn filtro_por_cuenta_y_gastos_de_grupo_usan_categoria_o_otros_gastos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-1", "USD"),
            cuenta("c-2", "USD"),
            categoria("cat-viajes", "Viajes", None),
            evento(
                "grupo-1",
                DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                    origen_id: "origen-1".to_string(),
                    cuenta_id: "c-1".to_string(),
                    grupo_id: "grupo-viajes".to_string(),
                    categoria_id: "cat-viajes".to_string(),
                    grupo_nombre: "Viajes".to_string(),
                    gasto_id: "g-1".to_string(),
                    concepto: "Hotel".to_string(),
                    monto: "35".to_string(),
                    fecha: "2026-11-02".to_string(),
                    con_residuo: false,
                }),
            ),
            gasto("m-2", "c-2", "cat-alimentacion", "10", "2026-11-02"),
        ] {
            almacen.guardar(e).unwrap();
        }
        let filtrado = consultar(&almacen, Some("c-1"));
        assert_eq!(
            filtrado
                .gastos_por_categoria
                .iter()
                .find(|categoria| categoria.categoria_id == "cat-viajes")
                .unwrap()
                .total_en_moneda_base
                .as_deref(),
            Some("35.00")
        );
        assert!(
            filtrado
                .gastos_por_categoria
                .iter()
                .all(|categoria| categoria.categoria_id != "cat-alimentacion")
        );

        let mut almacen_sin_categoria = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-1", "USD"),
            evento(
                "grupo-2",
                DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                    origen_id: "origen-2".to_string(),
                    cuenta_id: "c-1".to_string(),
                    grupo_id: "grupo-sin-categoria".to_string(),
                    categoria_id: "cat-otros-gastos".to_string(),
                    grupo_nombre: "Grupo sin categoría".to_string(),
                    gasto_id: "g-2".to_string(),
                    concepto: "Compra".to_string(),
                    monto: "20".to_string(),
                    fecha: "2026-11-02".to_string(),
                    con_residuo: false,
                }),
            ),
        ] {
            almacen_sin_categoria.guardar(e).unwrap();
        }
        let por_defecto = consultar(&almacen_sin_categoria, Some("c-1"));
        assert!(
            por_defecto
                .gastos_por_categoria
                .iter()
                .any(|categoria| categoria.categoria_id == CATEGORIA_OTROS_GASTOS)
        );
    }

    #[test]
    fn valora_cada_gasto_con_tasa_historica_y_expone_tasa_faltante() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-ves", "VES"),
            gasto(
                "m-con-tasa",
                "c-ves",
                "cat-alimentacion",
                "100",
                "2026-11-02",
            ),
            gasto(
                "m-sin-tasa",
                "c-ves",
                "cat-alimentacion",
                "50",
                "2026-11-01",
            ),
            evento(
                "tasa-1",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "t-1".to_string(),
                    origen: "VES".to_string(),
                    destino: "USD".to_string(),
                    valor: "10".to_string(),
                    fecha: "2026-11-02".to_string(),
                    fuente: "test".to_string(),
                }),
            ),
            evento(
                "moneda-base",
                DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                    codigo: "USD".to_string(),
                }),
            ),
        ] {
            almacen.guardar(e).unwrap();
        }

        let informe = consultar(&almacen, None);
        let alimentos = informe
            .gastos_por_categoria
            .iter()
            .find(|categoria| categoria.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(alimentos.total_en_moneda_base, None);
        assert_eq!(alimentos.tasas_faltantes.len(), 1);
        assert_eq!(alimentos.tasas_faltantes[0].movimiento_id, "m-sin-tasa");
        assert_eq!(alimentos.tasas_faltantes[0].origen, "VES");
        assert_eq!(alimentos.tasas_faltantes[0].destino, "USD");
    }

    #[test]
    fn una_tasa_del_20_de_noviembre_no_revalora_la_pizza_del_10() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-usd", "USD"),
            gasto("pizza", "c-usd", "cat-alimentacion", "30", "2026-11-10"),
            evento(
                "base-ves",
                DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                    codigo: "VES".to_string(),
                }),
            ),
            evento(
                "tasa-01",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "t-01".to_string(),
                    origen: "USD".to_string(),
                    destino: "VES".to_string(),
                    valor: "887".to_string(),
                    fecha: "2026-11-01".to_string(),
                    fuente: "test".to_string(),
                }),
            ),
            evento(
                "tasa-20",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "t-20".to_string(),
                    origen: "USD".to_string(),
                    destino: "VES".to_string(),
                    valor: "900".to_string(),
                    fecha: "2026-11-20".to_string(),
                    fuente: "test".to_string(),
                }),
            ),
        ] {
            almacen.guardar(e).unwrap();
        }

        let informe = consultar(&almacen, None);
        let alimentos = informe
            .gastos_por_categoria
            .iter()
            .find(|categoria| categoria.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(alimentos.total_en_moneda_base.as_deref(), Some("26610.00"));
    }

    #[test]
    fn convierte_el_gasto_a_la_moneda_del_presupuesto_y_detecta_exceso() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        for e in [
            cuenta("c-usd", "USD"),
            gasto("m-1", "c-usd", "cat-alimentacion", "10", "2026-11-02"),
            presupuesto("cat-alimentacion", "80", "VES"),
            evento(
                "tasa-usd-ves",
                DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "t-usd-ves".to_string(),
                    origen: "USD".to_string(),
                    destino: "VES".to_string(),
                    valor: "10".to_string(),
                    fecha: "2026-11-01".to_string(),
                    fuente: "test".to_string(),
                }),
            ),
        ] {
            almacen.guardar(e).unwrap();
        }

        let informe = consultar(&almacen, None);
        let avance = informe
            .presupuestos
            .iter()
            .find(|avance| avance.categoria_id == "cat-alimentacion")
            .unwrap();
        assert_eq!(avance.gastado.as_deref(), Some("100.00"));
        assert_eq!(avance.porcentaje.as_deref(), Some("125"));
        assert_eq!(avance.excedido.as_deref(), Some("20.00"));
        assert_eq!(avance.estado, Some(EstadoPresupuesto::Excedido));
        assert_eq!(avance.aviso, Some(AvisoPresupuesto::Excedido));
    }
}
