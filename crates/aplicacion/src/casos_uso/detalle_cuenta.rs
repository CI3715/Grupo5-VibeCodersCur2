use crate::puertos::{AlmacenEventos, DatosEvento};

use dominio::cambio::ErrorMonto;
use dominio::libro::{
    Ajuste, Cuenta, ErrorCuenta, ErrorMovimiento, Movimiento, TipoMovimiento, calcular_saldo,
};

use super::categorias::codigo_tipo;
use super::monedas::monedas_disponibles;
use super::proyeccion_categorias::proyectar_categorias;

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
    /// Verdadero si viene de la parte de un gasto de grupo. La interfaz lo
    /// marca como gasto de grupo y no ofrece corregirlo (RF-COM-10).
    pub es_gasto_grupo: bool,
    pub movimiento_original_id: Option<String>,
    /// Solo en los movimientos que se pueden corregir: el monto original más
    /// sus correcciones, sin signo. Es del que parte la próxima corrección.
    pub monto_vigente: Option<String>,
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
    /// Construye el caso de uso utilizando un almacén de eventos.
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    /// Reconstruye la cuenta, calcula su saldo actual y genera
    /// el historial que necesita la interfaz.
    pub fn ejecutar(
        &self,
        cuenta_id: &str,
    ) -> Result<ResultadoDetalleCuenta, ErrorDetalleCuenta<A::Error>> {
        let eventos = self.almacen.listar().map_err(ErrorDetalleCuenta::Almacen)?;

        let catalogo = monedas_disponibles(&eventos);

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
                    Some(Movimiento::desde_evento(datos, &cuenta))
                }
                DatosEvento::GastoDeGrupoAplicado(datos) if datos.cuenta_id == cuenta_id => {
                    Some(Movimiento::desde_gasto_de_grupo(datos, &cuenta))
                }
                _ => None,
            })
            .map(|resultado| resultado.map_err(ErrorDetalleCuenta::Movimiento))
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

        // Reconstruimos los nombres actuales, incluyendo categorías
        // renombradas, archivadas y eliminadas con historial.
        let categorias = proyectar_categorias(&eventos);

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
                        .find(|categoria| categoria.id == movimiento.categoria_id().valor())
                        .map(|categoria| categoria.nombre.clone())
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
                            es_gasto_grupo: false,
                            movimiento_original_id: None,
                            monto_vigente: Some(
                                Ajuste::monto_vigente(&movimiento, &ajustes)
                                    .map_err(ErrorDetalleCuenta::Movimiento)?
                                    .cantidad()
                                    .to_string(),
                            ),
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
                                .find(|categoria| categoria.id == movimiento.categoria_id().valor())
                        })
                        .map(|categoria| categoria.nombre.clone())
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
                            es_gasto_grupo: false,
                            movimiento_original_id: Some(ajuste.original_id().valor().to_string()),
                            monto_vigente: None,
                        },
                    ));
                }

                DatosEvento::GastoDeGrupoAplicado(datos) if datos.cuenta_id == cuenta_id => {
                    let movimiento = Movimiento::desde_gasto_de_grupo(datos, &cuenta)
                        .map_err(ErrorDetalleCuenta::Movimiento)?;
                    detalle.push((
                        datos.fecha.clone(),
                        evento.momento.clone(),
                        MovimientoDetalle {
                            id: movimiento.id().valor().to_string(),
                            fecha: movimiento.fecha().to_string(),
                            tipo: "gasto".to_string(),
                            categoria: format!("{} · {}", datos.grupo_nombre, datos.concepto),
                            nota: None,
                            monto: monto_movimiento(&movimiento),
                            corregido: false,
                            es_ajuste: false,
                            es_gasto_grupo: true,
                            movimiento_original_id: None,
                            monto_vigente: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::AlmacenEventosMemoria;
    use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};

    use dominio::libro::{
        CategoriaArchivada, CategoriaRenombrada, CuentaCreada, GastoDeGrupoAplicado,
        MovimientoCorregido, MovimientoRegistrado, TipoCuenta, TipoMovimiento,
    };

    fn guardar_evento(
        almacen: &mut AlmacenEventosMemoria,
        id: &str,
        momento: &str,
        datos: DatosEvento,
    ) {
        almacen
            .guardar(EventoLibro {
                id: id.to_string(),
                momento: momento.to_string(),
                dispositivo_origen: "test".to_string(),
                datos,
            })
            .unwrap();
    }

    #[test]
    fn calcula_saldo_y_composicion_desde_el_historial() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        // Saldo inicial: 1000 USD.
        guardar_evento(
            &mut almacen,
            "e-cuenta",
            "2026-10-20T08:00:00Z",
            DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: "cuenta-1".to_string(),
                nombre: "Billetera dólares".to_string(),
                tipo: TipoCuenta::Billetera,
                moneda: "USD".to_string(),
                saldo_inicial: "1000.00".to_string(),
            }),
        );

        // Ingreso de 800 USD.
        guardar_evento(
            &mut almacen,
            "e-ingreso",
            "2026-10-20T09:00:00Z",
            DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                movimiento_id: "ingreso-1".to_string(),
                cuenta_id: "cuenta-1".to_string(),
                tipo: TipoMovimiento::Ingreso,
                monto: "800.00".to_string(),
                fecha: "2026-10-20".to_string(),
                categoria_id: "cat-salario".to_string(),
                nota: Some("Pago mensual".to_string()),
            }),
        );

        // Gasto de 500 que realmente debía ser 50.
        guardar_evento(
            &mut almacen,
            "e-gasto",
            "2026-10-20T10:00:00Z",
            DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                movimiento_id: "gasto-1".to_string(),
                cuenta_id: "cuenta-1".to_string(),
                tipo: TipoMovimiento::Gasto,
                monto: "500.00".to_string(),
                fecha: "2026-10-20".to_string(),
                categoria_id: "cat-alimentacion".to_string(),
                nota: Some("Mercado".to_string()),
            }),
        );

        // Ajuste de +450.
        guardar_evento(
            &mut almacen,
            "e-ajuste",
            "2026-10-20T11:00:00Z",
            DatosEvento::MovimientoCorregido(MovimientoCorregido {
                ajuste_id: "ajuste-1".to_string(),
                cuenta_id: "cuenta-1".to_string(),
                movimiento_id: "gasto-1".to_string(),
                monto_correcto: "50.00".to_string(),
                diferencia: "450.00".to_string(),
                fecha: "2026-10-20".to_string(),
            }),
        );

        let detalle = DetalleCuenta::nuevo(&almacen).ejecutar("cuenta-1").unwrap();

        assert_eq!(detalle.saldo_inicial, "1000.00");
        assert_eq!(detalle.total_ingresos, "800.00");
        assert_eq!(detalle.total_gastos, "500.00");
        assert_eq!(detalle.total_ajustes, "450.00");

        // 1000 + 800 - 500 + 450 = 1750.
        assert_eq!(detalle.saldo_actual, "1750.00");

        assert_eq!(detalle.movimientos.len(), 3);

        let gasto = detalle
            .movimientos
            .iter()
            .find(|movimiento| movimiento.id == "gasto-1")
            .unwrap();

        assert!(gasto.corregido);
        assert_eq!(gasto.nota.as_deref(), Some("Mercado"));

        let ajuste = detalle
            .movimientos
            .iter()
            .find(|movimiento| movimiento.id == "ajuste-1")
            .unwrap();

        assert!(ajuste.es_ajuste);
        assert_eq!(ajuste.movimiento_original_id.as_deref(), Some("gasto-1"));
        assert!(!gasto.es_gasto_grupo);
        assert!(!ajuste.es_gasto_grupo);

        // Gasto de 500 corregido a 50: la próxima corrección parte de 50.
        assert_eq!(gasto.monto_vigente.as_deref(), Some("50.00"));
        assert_eq!(ajuste.monto_vigente, None);
    }

    #[test]
    fn la_parte_de_un_gasto_de_grupo_viene_marcada() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        guardar_evento(
            &mut almacen,
            "e-cuenta",
            "2026-11-20T08:00:00Z",
            DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: "efectivo-usd".to_string(),
                nombre: "Efectivo USD".to_string(),
                tipo: TipoCuenta::Billetera,
                moneda: "USD".to_string(),
                saldo_inicial: "200.00".to_string(),
            }),
        );
        guardar_evento(
            &mut almacen,
            "e-hotel",
            "2026-11-20T09:00:00Z",
            DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                origen_id: "evento-servidor-1".to_string(),
                cuenta_id: "efectivo-usd".to_string(),
                grupo_id: "grupo-1".to_string(),
                categoria_id: "cat-otros-gastos".to_string(),
                grupo_nombre: "Viaje a Mérida".to_string(),
                gasto_id: "gasto-hotel".to_string(),
                concepto: "Hotel".to_string(),
                monto: "33.33".to_string(),
                fecha: "2026-11-20".to_string(),
                con_residuo: false,
            }),
        );

        let detalle = DetalleCuenta::nuevo(&almacen)
            .ejecutar("efectivo-usd")
            .unwrap();

        assert_eq!(detalle.saldo_actual, "166.67");
        let hotel = &detalle.movimientos[0];
        assert!(hotel.es_gasto_grupo);
        assert_eq!(hotel.categoria, "Viaje a Mérida · Hotel");
    }

    #[test]
    fn historial_muestra_nombre_actual_de_categoria_archivada() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        guardar_evento(
            &mut almacen,
            "e-cuenta",
            "2026-12-01T08:00:00Z",
            DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: "cuenta-1".to_string(),
                nombre: "Billetera".to_string(),
                tipo: TipoCuenta::Billetera,
                moneda: "USD".to_string(),
                saldo_inicial: "100.00".to_string(),
            }),
        );

        guardar_evento(
            &mut almacen,
            "e-movimiento",
            "2026-12-01T09:00:00Z",
            DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                movimiento_id: "mov-1".to_string(),
                cuenta_id: "cuenta-1".to_string(),
                tipo: TipoMovimiento::Gasto,
                monto: "20.00".to_string(),
                fecha: "2026-12-01".to_string(),
                categoria_id: "cat-alimentacion".to_string(),
                nota: None,
            }),
        );

        guardar_evento(
            &mut almacen,
            "e-renombrar",
            "2026-12-02T10:00:00Z",
            DatosEvento::CategoriaRenombrada(CategoriaRenombrada {
                categoria_id: "cat-alimentacion".to_string(),
                nombre: "Comida".to_string(),
            }),
        );

        guardar_evento(
            &mut almacen,
            "e-archivar",
            "2026-12-03T10:00:00Z",
            DatosEvento::CategoriaArchivada(CategoriaArchivada {
                categoria_id: "cat-alimentacion".to_string(),
            }),
        );

        let resultado = DetalleCuenta::nuevo(&almacen).ejecutar("cuenta-1").unwrap();

        assert_eq!(resultado.movimientos.len(), 1);
        assert_eq!(resultado.movimientos[0].categoria, "Comida");
        assert_eq!(resultado.saldo_actual, "80.00");
    }
}
