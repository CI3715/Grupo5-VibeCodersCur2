use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::cambio::{ErrorMonto, Moneda, Monto};
use dominio::libro::{
    Ajuste, Categoria, Cuenta, ErrorCuenta, ErrorMovimiento, Fecha, IdCategoria, IdMovimiento,
    Movimiento, TipoMovimiento, calcular_saldo,
};
use rust_decimal::Decimal;

use super::categorias::tipo_desde_codigo;
use super::monedas::monedas_disponibles;
use super::proyeccion_categorias::proyectar_categorias;

/// Datos necesarios para registrar un ingreso o gasto.
///
/// La moneda no se recibe desde la interfaz porque siempre
/// se obtiene directamente de la cuenta seleccionada.
pub struct SolicitudRegistrarMovimiento {
    pub cuenta_id: String,
    pub tipo: String,
    pub monto: String,
    pub fecha: String,
    pub categoria_id: String,
    pub nota: Option<String>,
}

/// Movimiento registrado junto con el saldo en que queda la cuenta.
///
/// Un saldo negativo no impide registrar (una tarjeta o un descuido
/// pueden dejarlo así), pero la interfaz debe advertirlo.
#[derive(Debug)]
pub struct ResultadoRegistrarMovimiento {
    pub movimiento: Movimiento,
    pub saldo_resultante: Monto,
    pub saldo_negativo: bool,
}

/// Vista previa del saldo, sin registrar nada.
#[derive(Debug)]
pub struct PrevisualizacionSaldo {
    pub saldo_actual: Monto,
    pub saldo_resultante: Monto,
    pub saldo_negativo: bool,
}

/// Errores que pueden ocurrir al registrar un movimiento.
#[derive(Debug)]
pub enum ErrorRegistrarMovimiento<E> {
    CuentaNoExiste { cuenta_id: String },
    CategoriaNoExiste { categoria_id: String },
    TipoDesconocido { tipo: String },
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
    Monto(ErrorMonto),
    Almacen(E),
}

impl<E> ErrorRegistrarMovimiento<E> {
    /// Campo de la interfaz asociado al error cuando aplica.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::CuentaNoExiste { .. } | Self::Cuenta(_) => Some("cuenta"),

            Self::CategoriaNoExiste { .. } => Some("categoria"),

            Self::TipoDesconocido { .. } => Some("tipo"),

            Self::Movimiento(error) => Some(error.campo()),

            Self::Monto(_) | Self::Almacen(_) => None,
        }
    }
}

/// Caso de uso encargado de registrar ingresos y gastos
/// como eventos inmutables del libro.
pub struct RegistrarMovimiento<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    almacen: &'a mut A,
    reloj: &'a R,
    generador_ids: &'a G,
    dispositivo: &'a D,
}

impl<'a, A, R, G, D> RegistrarMovimiento<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    /// Construye el caso de uso con sus dependencias.
    pub fn nuevo(
        almacen: &'a mut A,
        reloj: &'a R,
        generador_ids: &'a G,
        dispositivo: &'a D,
    ) -> Self {
        Self {
            almacen,
            reloj,
            generador_ids,
            dispositivo,
        }
    }

    /// Valida el movimiento mediante el dominio, registra un evento
    /// MovimientoRegistrado en el libro y avisa si el saldo queda negativo.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudRegistrarMovimiento,
    ) -> Result<ResultadoRegistrarMovimiento, ErrorRegistrarMovimiento<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorRegistrarMovimiento::Almacen)?;

        let catalogo = monedas_disponibles(&eventos);

        let cuenta = buscar_cuenta(&eventos, &catalogo, &solicitud.cuenta_id)?;

        let tipo = tipo_desde_codigo(&solicitud.tipo).ok_or_else(|| {
            ErrorRegistrarMovimiento::TipoDesconocido {
                tipo: solicitud.tipo.clone(),
            }
        })?;

        // Reconstruimos las categorías y excluimos las que
        // no pueden utilizarse en movimientos nuevos.
        let categorias = proyectar_categorias(&eventos);

        let seleccionada = categorias
            .iter()
            .find(|categoria| {
                categoria.id == solicitud.categoria_id
                    && !categoria.archivada
                    && !categoria.eliminada
            })
            .ok_or_else(|| ErrorRegistrarMovimiento::CategoriaNoExiste {
                categoria_id: solicitud.categoria_id.clone(),
            })?;

        let categoria = Categoria::nueva_con_padre(
            IdCategoria::nuevo(&seleccionada.id),
            &seleccionada.nombre,
            seleccionada.tipo,
            seleccionada.padre_id.clone(),
        );

        // El reloj se inyecta para que la validación de fecha futura
        // pueda probarse sin depender de la fecha real del equipo.
        let hoy =
            Fecha::desde_texto(&self.reloj.hoy()).map_err(ErrorRegistrarMovimiento::Movimiento)?;

        let movimiento = Movimiento::registrar(
            IdMovimiento::nuevo(&self.generador_ids.generar()),
            &cuenta,
            tipo,
            &solicitud.monto,
            &solicitud.fecha,
            &categoria,
            hoy,
        )
        .map_err(ErrorRegistrarMovimiento::Movimiento)?;

        // Saldo en que queda la cuenta con este movimiento, calculado igual
        // que en ListarCuentas: desde todo el historial de la cuenta.
        let (mut movimientos, ajustes) = historial_de_cuenta(&eventos, &cuenta)?;
        movimientos.push(movimiento.clone());

        let saldo_resultante = calcular_saldo(&cuenta, &movimientos, &ajustes)
            .map_err(ErrorRegistrarMovimiento::Monto)?
            .saldo;
        let saldo_negativo = es_negativo(&saldo_resultante);

        // La nota es opcional. Una cadena vacía o compuesta solo
        // por espacios se trata como ausencia de nota.
        let nota = solicitud
            .nota
            .as_deref()
            .map(str::trim)
            .filter(|texto| !texto.is_empty())
            .map(str::to_string);

        let mut datos = movimiento.evento_registro();
        datos.nota = nota;

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::MovimientoRegistrado(datos),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorRegistrarMovimiento::Almacen)?;

        Ok(ResultadoRegistrarMovimiento {
            movimiento,
            saldo_resultante,
            saldo_negativo,
        })
    }

    /// Saldo en que quedaría la cuenta con un ingreso o gasto de `monto`, sin
    /// guardar nada. La interfaz lo usa para avisar antes de registrar.
    pub fn previsualizar_saldo(
        &self,
        cuenta_id: &str,
        tipo: &str,
        monto: &str,
    ) -> Result<PrevisualizacionSaldo, ErrorRegistrarMovimiento<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorRegistrarMovimiento::Almacen)?;
        let catalogo = monedas_disponibles(&eventos);
        let cuenta = buscar_cuenta(&eventos, &catalogo, cuenta_id)?;
        let tipo =
            tipo_desde_codigo(tipo).ok_or_else(|| ErrorRegistrarMovimiento::TipoDesconocido {
                tipo: tipo.to_string(),
            })?;

        let invalido = |e| ErrorRegistrarMovimiento::Movimiento(ErrorMovimiento::MontoInvalido(e));
        let monto = Monto::desde_texto(monto, cuenta.moneda()).map_err(invalido)?;
        if monto.cantidad() <= Decimal::ZERO {
            return Err(ErrorRegistrarMovimiento::Movimiento(
                ErrorMovimiento::MontoNoPositivo,
            ));
        }

        let (movimientos, ajustes) = historial_de_cuenta(&eventos, &cuenta)?;
        let saldo_actual = calcular_saldo(&cuenta, &movimientos, &ajustes)
            .map_err(ErrorRegistrarMovimiento::Monto)?
            .saldo;
        let efecto = match tipo {
            TipoMovimiento::Ingreso => monto,
            TipoMovimiento::Gasto => Monto::nuevo(-monto.cantidad(), cuenta.moneda())
                .map_err(ErrorRegistrarMovimiento::Monto)?,
        };
        let saldo_resultante = saldo_actual
            .sumar(&efecto)
            .map_err(ErrorRegistrarMovimiento::Monto)?;

        Ok(PrevisualizacionSaldo {
            saldo_negativo: es_negativo(&saldo_resultante),
            saldo_actual,
            saldo_resultante,
        })
    }
}

/// Busca la cuenta por su evento de creación.
fn buscar_cuenta<E>(
    eventos: &[EventoLibro],
    catalogo: &[Moneda],
    cuenta_id: &str,
) -> Result<Cuenta, ErrorRegistrarMovimiento<E>> {
    let evento_cuenta = eventos
        .iter()
        .find_map(|evento| match &evento.datos {
            DatosEvento::CuentaCreada(datos) if datos.cuenta_id == cuenta_id => Some(datos),
            _ => None,
        })
        .ok_or_else(|| ErrorRegistrarMovimiento::CuentaNoExiste {
            cuenta_id: cuenta_id.to_string(),
        })?;
    Cuenta::desde_evento(evento_cuenta, catalogo).map_err(ErrorRegistrarMovimiento::Cuenta)
}

/// Movimientos (propios y partes de gastos de grupo) y ajustes de la cuenta.
fn historial_de_cuenta<E>(
    eventos: &[EventoLibro],
    cuenta: &Cuenta,
) -> Result<(Vec<Movimiento>, Vec<Ajuste>), ErrorRegistrarMovimiento<E>> {
    let id = cuenta.id().valor();
    let movimientos = eventos
        .iter()
        .filter_map(|evento| match &evento.datos {
            DatosEvento::MovimientoRegistrado(datos) if datos.cuenta_id == id => {
                Some(Movimiento::desde_evento(datos, cuenta))
            }
            DatosEvento::GastoDeGrupoAplicado(datos) if datos.cuenta_id == id => {
                Some(Movimiento::desde_gasto_de_grupo(datos, cuenta))
            }
            _ => None,
        })
        .map(|resultado| resultado.map_err(ErrorRegistrarMovimiento::Movimiento))
        .collect::<Result<Vec<_>, _>>()?;
    let ajustes = eventos
        .iter()
        .filter_map(|evento| match &evento.datos {
            DatosEvento::MovimientoCorregido(datos) if datos.cuenta_id == id => Some(datos),
            _ => None,
        })
        .map(|datos| {
            Ajuste::desde_evento(datos, cuenta).map_err(ErrorRegistrarMovimiento::Movimiento)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((movimientos, ajustes))
}

/// Cero no cuenta como negativo.
fn es_negativo(saldo: &Monto) -> bool {
    saldo.cantidad().is_sign_negative() && !saldo.cantidad().is_zero()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};

    use dominio::libro::{CuentaCreada, TipoCuenta};

    /// Inserta directamente una cuenta previa para poder
    /// probar el registro de movimientos de forma aislada.
    fn guardar_cuenta(almacen: &mut AlmacenEventosMemoria) {
        almacen
            .guardar(EventoLibro {
                id: "evento-cuenta".to_string(),
                momento: "2026-10-20T10:00:00Z".to_string(),
                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::CuentaCreada(CuentaCreada {
                    cuenta_id: "cuenta-1".to_string(),
                    nombre: "Banco".to_string(),
                    tipo: TipoCuenta::Banco,
                    moneda: "USD".to_string(),
                    saldo_inicial: "100.00".to_string(),
                }),
            })
            .unwrap();
    }

    fn previsualizar(
        almacen: &mut AlmacenEventosMemoria,
        tipo: &str,
        monto: &str,
    ) -> Result<PrevisualizacionSaldo, ErrorRegistrarMovimiento<std::convert::Infallible>> {
        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");
        RegistrarMovimiento::nuevo(almacen, &reloj, &generador, &dispositivo)
            .previsualizar_saldo("cuenta-1", tipo, monto)
            .map_err(|e| match e {
                ErrorRegistrarMovimiento::Movimiento(m) => ErrorRegistrarMovimiento::Movimiento(m),
                otro => panic!("error inesperado: {otro:?}"),
            })
    }

    #[test]
    fn la_vista_previa_da_el_saldo_sin_registrar() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let gasto = previsualizar(&mut almacen, "gasto", "30").unwrap();
        assert_eq!(gasto.saldo_actual.cantidad().to_string(), "100.00");
        assert_eq!(gasto.saldo_resultante.cantidad().to_string(), "70.00");
        assert!(!gasto.saldo_negativo);

        let ingreso = previsualizar(&mut almacen, "ingreso", "30").unwrap();
        assert_eq!(ingreso.saldo_resultante.cantidad().to_string(), "130.00");

        assert_eq!(almacen.listar().unwrap().len(), 1);
    }

    #[test]
    fn la_vista_previa_avisa_el_saldo_negativo_pero_no_el_cero() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        assert!(
            previsualizar(&mut almacen, "gasto", "100.01")
                .unwrap()
                .saldo_negativo
        );
        assert!(
            !previsualizar(&mut almacen, "gasto", "100")
                .unwrap()
                .saldo_negativo
        );
    }

    #[test]
    fn la_vista_previa_rechaza_montos_invalidos_en_el_campo_monto() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        for monto in ["0", "-5", "abc", "1.234"] {
            let error = previsualizar(&mut almacen, "gasto", monto).unwrap_err();
            assert_eq!(error.campo(), Some("monto"), "{monto}");
        }
    }

    #[test]
    fn registra_un_gasto_y_guarda_su_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador =
            GeneradorIdsFalso::nuevo(vec!["mov-1".to_string(), "evento-mov-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let movimiento = {
            let mut caso =
                RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: "cuenta-1".to_string(),
                tipo: "gasto".to_string(),
                monto: "25.50".to_string(),
                fecha: "2026-10-20".to_string(),
                categoria_id: "cat-alimentacion".to_string(),
                nota: Some("Mercado del sábado".to_string()),
            })
            .unwrap()
            .movimiento
        };

        assert_eq!(movimiento.id().valor(), "mov-1");
        assert_eq!(movimiento.monto().cantidad().to_string(), "25.50");

        let eventos = almacen.listar().unwrap();

        let evento_movimiento = eventos
            .iter()
            .find_map(|evento| match &evento.datos {
                DatosEvento::MovimientoRegistrado(datos) => Some(datos),
                _ => None,
            })
            .expect("se esperaba MovimientoRegistrado");

        assert_eq!(
            evento_movimiento.nota.as_deref(),
            Some("Mercado del sábado")
        );

        assert!(
            eventos
                .iter()
                .any(|evento| { matches!(evento.datos, DatosEvento::MovimientoRegistrado(_)) })
        );
    }

    /// Registra un gasto de `monto` en la cuenta de prueba (saldo inicial 100.00).
    fn registrar_gasto(
        almacen: &mut AlmacenEventosMemoria,
        id: &str,
        monto: &str,
    ) -> ResultadoRegistrarMovimiento {
        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![id.to_string(), format!("evento-{id}")]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        RegistrarMovimiento::nuevo(almacen, &reloj, &generador, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: "cuenta-1".to_string(),
                tipo: "gasto".to_string(),
                monto: monto.to_string(),
                fecha: "2026-10-20".to_string(),
                categoria_id: "cat-alimentacion".to_string(),
                nota: None,
            })
            .unwrap()
    }

    #[test]
    fn advierte_si_el_saldo_queda_negativo_pero_registra_igual() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let primero = registrar_gasto(&mut almacen, "mov-1", "60");
        assert_eq!(primero.saldo_resultante.cantidad().to_string(), "40.00");
        assert!(!primero.saldo_negativo);

        // El saldo resultante cuenta los movimientos anteriores de la cuenta.
        let segundo = registrar_gasto(&mut almacen, "mov-2", "50");
        assert_eq!(segundo.saldo_resultante.cantidad().to_string(), "-10.00");
        assert!(segundo.saldo_negativo);

        let registrados = almacen
            .listar()
            .unwrap()
            .iter()
            .filter(|evento| matches!(evento.datos, DatosEvento::MovimientoRegistrado(_)))
            .count();
        assert_eq!(registrados, 2, "la advertencia no impide registrar");
    }

    #[test]
    fn no_advierte_si_el_saldo_queda_en_cero() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let resultado = registrar_gasto(&mut almacen, "mov-1", "100");

        assert!(resultado.saldo_resultante.cantidad().is_zero());
        assert!(!resultado.saldo_negativo);
    }

    #[test]
    fn rechaza_monto_cero_o_negativo() {
        for monto in ["0", "-10"] {
            let mut almacen = AlmacenEventosMemoria::nuevo();
            guardar_cuenta(&mut almacen);

            let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

            let generador = GeneradorIdsFalso::nuevo(vec!["mov-1".to_string()]);

            let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

            let error = {
                let mut caso =
                    RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

                caso.ejecutar(SolicitudRegistrarMovimiento {
                    cuenta_id: "cuenta-1".to_string(),
                    tipo: "gasto".to_string(),
                    monto: monto.to_string(),
                    fecha: "2026-10-20".to_string(),
                    categoria_id: "cat-alimentacion".to_string(),
                    nota: None,
                })
                .unwrap_err()
            };

            assert_eq!(error.campo(), Some("monto"));
        }
    }

    #[test]
    fn rechaza_monto_con_demasiados_decimales() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["mov-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso =
                RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: "cuenta-1".to_string(),
                tipo: "gasto".to_string(),
                monto: "10.555".to_string(),
                fecha: "2026-10-20".to_string(),
                categoria_id: "cat-alimentacion".to_string(),
                nota: None,
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("monto"));
    }

    #[test]
    fn rechaza_categoria_del_tipo_equivocado() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["mov-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso =
                RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: "cuenta-1".to_string(),
                tipo: "gasto".to_string(),
                monto: "10.00".to_string(),
                fecha: "2026-10-20".to_string(),

                // Salario es una categoría de ingreso.
                categoria_id: "cat-salario".to_string(),
                nota: None,
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("categoria"));
    }

    #[test]
    fn rechaza_fecha_futura() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        guardar_cuenta(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["mov-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso =
                RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: "cuenta-1".to_string(),
                tipo: "gasto".to_string(),
                monto: "10.00".to_string(),
                fecha: "2026-10-21".to_string(),
                categoria_id: "cat-alimentacion".to_string(),
                nota: None,
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("fecha"));
    }

    #[test]
    fn rechaza_categoria_vacia_o_inexistente() {
        for categoria_id in ["", "cat-no-existe"] {
            let mut almacen = AlmacenEventosMemoria::nuevo();
            guardar_cuenta(&mut almacen);

            let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

            let generador = GeneradorIdsFalso::nuevo(vec![]);

            let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

            let error = {
                let mut caso =
                    RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

                caso.ejecutar(SolicitudRegistrarMovimiento {
                    cuenta_id: "cuenta-1".to_string(),
                    tipo: "gasto".to_string(),
                    monto: "10.00".to_string(),
                    fecha: "2026-10-20".to_string(),
                    categoria_id: categoria_id.to_string(),
                    nota: None,
                })
                .unwrap_err()
            };

            assert_eq!(error.campo(), Some("categoria"));
        }
    }
}
