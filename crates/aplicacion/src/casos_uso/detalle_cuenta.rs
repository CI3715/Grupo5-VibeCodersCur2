use crate::puertos::{AlmacenEventos, DatosEvento};

use dominio::cambio::{ErrorMonto, catalogo_de_fabrica};
use dominio::libro::{
    Ajuste, Cuenta, ErrorCuenta, ErrorMovimiento, Movimiento, TipoMovimiento, calcular_saldo,
};

use super::categorias::{categorias_de_fabrica, codigo_tipo};

/// Movimiento preparado para mostrarse en el detalle de una cuenta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovimientoDetalle {
    pub id: String,
    pub fecha: String,
    pub tipo: String,
    pub categoria: String,

    // El dominio todavía no persiste la nota.
    // Se mantiene el campo para no cambiar después el contrato con la interfaz.
    pub nota: Option<String>,

    pub monto: String,
    pub corregido: bool,
    pub es_ajuste: bool,
    pub movimiento_original_id: Option<String>,
}

/// Información completa de una cuenta y de cómo se compone su saldo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoDetalleCuenta {
    pub id: String,
    pub nombre: String,
    pub tipo: String,
    pub moneda: String,

    pub saldo_actual: String,
    pub saldo_inicial: String,
    pub total_ingresos: String,
    pub total_gastos: String,
    pub total_ajustes: String,

    pub movimientos: Vec<MovimientoDetalle>,
}

/// Errores que pueden ocurrir al reconstruir el detalle de una cuenta.
#[derive(Debug)]
pub enum ErrorDetalleCuenta<E> {
    CuentaNoExiste { cuenta_id: String },
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
    Monto(ErrorMonto),
    Almacen(E),
}

/// Caso de uso que reconstruye el estado completo de una cuenta
/// a partir de su historial de eventos.
pub struct DetalleCuenta<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> DetalleCuenta<'a, A>
where
    A: AlmacenEventos,
{
    /// Reconstruye la cuenta, calcula su saldo actual y genera
    /// el historial que necesita la interfaz.
    pub fn ejecutar(
        &self,
        cuenta_id: &str,
    ) -> Result<ResultadoDetalleCuenta, ErrorDetalleCuenta<A::Error>> {
        let eventos = self.almacen.listar().map_err(ErrorDetalleCuenta::Almacen)?;

        let catalogo = catalogo_de_fabrica();

        // Busca el evento con el que fue creada la cuenta.
        let evento_cuenta = eventos
            .iter()
            .find_map(|evento| match &evento.datos {
                DatosEvento::CuentaCreada(datos) if datos.cuenta_id == cuenta_id => Some(datos),

                _ => None,
            })
            .ok_or_else(|| ErrorDetalleCuenta::CuentaNoExiste {
                cuenta_id: cuenta_id.to_string(),
            })?;

        let cuenta =
            Cuenta::desde_evento(evento_cuenta, &catalogo).map_err(ErrorDetalleCuenta::Cuenta)?;

        // Reconstruye todos los movimientos originales de esta cuenta.
        let movimientos: Vec<Movimiento> = eventos
            .iter()
            .filter_map(|evento| match &evento.datos {
                DatosEvento::MovimientoRegistrado(datos) if datos.cuenta_id == cuenta_id => {
                    Some(datos)
                }

                _ => None,
            })
            .map(|datos| {
                Movimiento::desde_evento(datos, &cuenta).map_err(ErrorDetalleCuenta::Movimiento)
            })
            .collect::<Result<Vec<_>, _>>()?;

        // Reconstruye todos los ajustes de esta cuenta.
        let ajustes: Vec<Ajuste> = eventos
            .iter()
            .filter_map(|evento| match &evento.datos {
                DatosEvento::MovimientoCorregido(datos) if datos.cuenta_id == cuenta_id => {
                    Some(datos)
                }

                _ => None,
            })
            .map(|datos| {
                Ajuste::desde_evento(datos, &cuenta).map_err(ErrorDetalleCuenta::Movimiento)
            })
            .collect::<Result<Vec<_>, _>>()?;

        // El dominio calcula siempre el saldo desde los movimientos,
        // nunca desde un saldo precalculado.
        let composicion =
            calcular_saldo(&cuenta, &movimientos, &ajustes).map_err(ErrorDetalleCuenta::Monto)?;

        // Categorías disponibles para mostrar sus nombres.
        let mut categorias = categorias_de_fabrica();

        categorias.extend(eventos.iter().filter_map(|evento| match &evento.datos {
            DatosEvento::CategoriaCreada(datos) => {
                Some(dominio::libro::Categoria::desde_evento(datos))
            }

            _ => None,
        }));

        // Guardamos también el momento del evento para ordenar correctamente
        // dos movimientos que tengan la misma fecha.
        let mut detalle: Vec<(String, String, MovimientoDetalle)> = Vec::new();

        for evento in &eventos {
            match &evento.datos {
                DatosEvento::MovimientoRegistrado(datos) if datos.cuenta_id == cuenta_id => {
                    let movimiento = Movimiento::desde_evento(datos, &cuenta)
                        .map_err(ErrorDetalleCuenta::Movimiento)?;

                    let categoria = categorias
                        .iter()
                        .find(|categoria| categoria.id() == movimiento.categoria_id())
                        .map(|categoria| categoria.nombre().to_string())
                        .unwrap_or_else(|| movimiento.categoria_id().valor().to_string());

                    let corregido = ajustes
                        .iter()
                        .any(|ajuste| ajuste.original_id() == movimiento.id());

                    detalle.push((
                        datos.fecha.clone(),
                        evento.momento.clone(),
                        MovimientoDetalle {
                            id: movimiento.id().valor().to_string(),
                            fecha: movimiento.fecha().to_string(),
                            tipo: codigo_tipo(movimiento.tipo()).to_string(),
                            categoria,
                            nota: datos.nota.clone(),
                            monto: monto_movimiento(&movimiento),
                            corregido,
                            es_ajuste: false,
                            movimiento_original_id: None,
                        },
                    ));
                }

                DatosEvento::MovimientoCorregido(datos) if datos.cuenta_id == cuenta_id => {
                    let ajuste = Ajuste::desde_evento(datos, &cuenta)
                        .map_err(ErrorDetalleCuenta::Movimiento)?;

                    // El ajuste conserva la categoría del movimiento original.
                    let categoria = movimientos
                        .iter()
                        .find(|movimiento| movimiento.id() == ajuste.original_id())
                        .and_then(|movimiento| {
                            categorias
                                .iter()
                                .find(|categoria| categoria.id() == movimiento.categoria_id())
                        })
                        .map(|categoria| categoria.nombre().to_string())
                        .unwrap_or_else(|| "Ajuste".to_string());

                    detalle.push((
                        datos.fecha.clone(),
                        evento.momento.clone(),
                        MovimientoDetalle {
                            id: ajuste.id().valor().to_string(),
                            fecha: ajuste.fecha().to_string(),
                            tipo: "ajuste".to_string(),
                            categoria,
                            nota: None,
                            monto: monto_ajuste(&ajuste),
                            corregido: false,
                            es_ajuste: true,
                            movimiento_original_id: Some(ajuste.original_id().valor().to_string()),
                        },
                    ));
                }

                _ => {}
            }
        }

        // Más reciente primero. Si tienen la misma fecha se utiliza
        // el momento en que fue registrado el evento.
        detalle.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

        Ok(ResultadoDetalleCuenta {
            id: cuenta.id().valor().to_string(),
            nombre: cuenta.nombre().to_string(),
            tipo: cuenta.tipo().codigo().to_string(),
            moneda: cuenta.moneda().codigo().to_string(),

            saldo_actual: composicion.saldo.cantidad().to_string(),
            saldo_inicial: composicion.saldo_inicial.cantidad().to_string(),

            total_ingresos: composicion.ingresos.cantidad().to_string(),

            total_gastos: composicion.gastos.cantidad().to_string(),

            total_ajustes: composicion.ajustes.cantidad().to_string(),

            movimientos: detalle
                .into_iter()
                .map(|(_, _, movimiento)| movimiento)
                .collect(),
        })
    }
}

/// Devuelve el efecto del movimiento con signo para la interfaz.
fn monto_movimiento(movimiento: &Movimiento) -> String {
    let cantidad = movimiento.monto().cantidad().to_string();

    match movimiento.tipo() {
        TipoMovimiento::Ingreso => format!("+{cantidad}"),
        TipoMovimiento::Gasto => format!("-{cantidad}"),
    }
}

/// Devuelve el efecto ya calculado del ajuste con su signo.
fn monto_ajuste(ajuste: &Ajuste) -> String {
    let cantidad = ajuste.diferencia().cantidad().to_string();

    if cantidad.starts_with('-') {
        cantidad
    } else {
        format!("+{cantidad}")
    }
}
