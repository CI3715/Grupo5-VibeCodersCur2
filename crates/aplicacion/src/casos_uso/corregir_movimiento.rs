use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::{
    Ajuste, Cuenta, ErrorCuenta, ErrorMovimiento, IdMovimiento, Movimiento, calcular_saldo,
};

use super::monedas::monedas_disponibles;

/// Datos necesarios para corregir un movimiento existente.
pub struct SolicitudCorregirMovimiento {
    pub movimiento_id: String,
    pub monto_correcto: String,
}

/// Vista previa de una corrección, sin guardar nada. Montos sin redondear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrevisualizacionCorreccion {
    /// Efecto en el saldo, con signo.
    pub diferencia: String,
    pub saldo_actual: String,
    pub saldo_resultante: String,
    /// La corrección baja el saldo y lo deja por debajo de cero.
    pub queda_negativo: bool,
}

/// Errores que pueden ocurrir al corregir un movimiento.
#[derive(Debug)]
pub enum ErrorCorregirMovimiento<E> {
    MovimientoNoExiste { movimiento_id: String },
    MovimientoDeGrupo { movimiento_id: String },
    CuentaNoExiste { cuenta_id: String },
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
    Almacen(E),
}

impl<E> ErrorCorregirMovimiento<E> {
    /// Campo de la interfaz asociado al error cuando aplica.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::MovimientoNoExiste { .. } | Self::MovimientoDeGrupo { .. } => Some("movimiento"),

            Self::CuentaNoExiste { .. } | Self::Cuenta(_) => Some("cuenta"),

            Self::Movimiento(error) => Some(error.campo()),

            Self::Almacen(_) => None,
        }
    }
}

/// Caso de uso encargado de corregir un movimiento sin
/// modificar ni eliminar el evento original.
pub struct CorregirMovimiento<'a, A, R, G, D>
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

impl<'a, A, R, G, D> CorregirMovimiento<'a, A, R, G, D>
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

    /// Calcula y registra un ajuste que lleva el movimiento
    /// original al monto correcto indicado.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudCorregirMovimiento,
    ) -> Result<Ajuste, ErrorCorregirMovimiento<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorCorregirMovimiento::Almacen)?;

        let (ajuste, _) = calcular_ajuste(&eventos, &solicitud, || {
            IdMovimiento::nuevo(&self.generador_ids.generar())
        })?;

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),

            datos: DatosEvento::MovimientoCorregido(ajuste.evento_correccion()),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorCorregirMovimiento::Almacen)?;

        Ok(ajuste)
    }

    /// Lo que haría `ejecutar` sin guardar nada: cuánto cambia el saldo y en
    /// cuánto queda. La interfaz lo muestra mientras se escribe el monto.
    pub fn previsualizar(
        &self,
        solicitud: &SolicitudCorregirMovimiento,
    ) -> Result<PrevisualizacionCorreccion, ErrorCorregirMovimiento<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorCorregirMovimiento::Almacen)?;

        let (ajuste, cuenta) = calcular_ajuste(&eventos, solicitud, || {
            IdMovimiento::nuevo("previsualizacion")
        })?;

        let id_cuenta = cuenta.id().valor();
        let mut movimientos = Vec::new();
        let mut ajustes = Vec::new();
        for evento in &eventos {
            match &evento.datos {
                DatosEvento::MovimientoRegistrado(datos) if datos.cuenta_id == id_cuenta => {
                    movimientos.push(
                        Movimiento::desde_evento(datos, &cuenta)
                            .map_err(ErrorCorregirMovimiento::Movimiento)?,
                    );
                }
                DatosEvento::GastoDeGrupoAplicado(datos) if datos.cuenta_id == id_cuenta => {
                    movimientos.push(
                        Movimiento::desde_gasto_de_grupo(datos, &cuenta)
                            .map_err(ErrorCorregirMovimiento::Movimiento)?,
                    );
                }
                DatosEvento::MovimientoCorregido(datos) if datos.cuenta_id == id_cuenta => {
                    ajustes.push(
                        Ajuste::desde_evento(datos, &cuenta)
                            .map_err(ErrorCorregirMovimiento::Movimiento)?,
                    );
                }
                _ => {}
            }
        }

        let monto =
            |error| ErrorCorregirMovimiento::Movimiento(ErrorMovimiento::MontoInvalido(error));
        let saldo = calcular_saldo(&cuenta, &movimientos, &ajustes)
            .map_err(monto)?
            .saldo;
        let saldo_resultante = saldo.sumar(ajuste.diferencia()).map_err(monto)?;

        Ok(PrevisualizacionCorreccion {
            diferencia: ajuste.diferencia().cantidad().to_string(),
            saldo_actual: saldo.cantidad().to_string(),
            queda_negativo: saldo_resultante.cantidad().is_sign_negative()
                && !saldo_resultante.cantidad().is_zero()
                && ajuste.diferencia().cantidad().is_sign_negative(),
            saldo_resultante: saldo_resultante.cantidad().to_string(),
        })
    }
}

/// Reconstruye el original y sus correcciones y calcula el ajuste. Lo usan
/// `ejecutar` y `previsualizar`, así los dos dan siempre lo mismo.
fn calcular_ajuste<E>(
    eventos: &[EventoLibro],
    solicitud: &SolicitudCorregirMovimiento,
    // El id se pide recién al final: si la corrección no es válida no se
    // gasta ninguno.
    id: impl FnOnce() -> IdMovimiento,
) -> Result<(Ajuste, Cuenta), ErrorCorregirMovimiento<E>> {
    if eventos.iter().any(|evento| {
        matches!(
            &evento.datos,
            DatosEvento::GastoDeGrupoAplicado(datos)
                if datos.origen_id == solicitud.movimiento_id
        )
    }) {
        return Err(ErrorCorregirMovimiento::MovimientoDeGrupo {
            movimiento_id: solicitud.movimiento_id.clone(),
        });
    }

    // Solamente MovimientoRegistrado puede corregirse.
    // Los eventos MovimientoCorregido nunca se corrigen directamente.
    let evento_original = eventos
        .iter()
        .find_map(|evento| match &evento.datos {
            DatosEvento::MovimientoRegistrado(datos)
                if datos.movimiento_id == solicitud.movimiento_id =>
            {
                Some(datos)
            }

            _ => None,
        })
        .ok_or_else(|| ErrorCorregirMovimiento::MovimientoNoExiste {
            movimiento_id: solicitud.movimiento_id.clone(),
        })?;

    let catalogo = monedas_disponibles(eventos);

    // Recupera la cuenta del movimiento para reconstruir
    // correctamente sus montos y moneda.
    let evento_cuenta = eventos
        .iter()
        .find_map(|evento| match &evento.datos {
            DatosEvento::CuentaCreada(datos) if datos.cuenta_id == evento_original.cuenta_id => {
                Some(datos)
            }

            _ => None,
        })
        .ok_or_else(|| ErrorCorregirMovimiento::CuentaNoExiste {
            cuenta_id: evento_original.cuenta_id.clone(),
        })?;

    let cuenta =
        Cuenta::desde_evento(evento_cuenta, &catalogo).map_err(ErrorCorregirMovimiento::Cuenta)?;

    let original = Movimiento::desde_evento(evento_original, &cuenta)
        .map_err(ErrorCorregirMovimiento::Movimiento)?;

    // Reconstruye solamente las correcciones que corresponden
    // al movimiento original. Así una segunda corrección parte
    // del monto vigente, no nuevamente del monto inicial.
    let anteriores: Vec<Ajuste> = eventos
        .iter()
        .filter_map(|evento| match &evento.datos {
            DatosEvento::MovimientoCorregido(datos)
                if datos.movimiento_id == solicitud.movimiento_id =>
            {
                Some(datos)
            }

            _ => None,
        })
        .map(|datos| {
            Ajuste::desde_evento(datos, &cuenta).map_err(ErrorCorregirMovimiento::Movimiento)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let ajuste = Ajuste::por_diferencia(id(), &original, &anteriores, &solicitud.monto_correcto)
        .map_err(ErrorCorregirMovimiento::Movimiento)?;

    Ok((ajuste, cuenta))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};

    use dominio::libro::{CuentaCreada, MovimientoRegistrado, TipoCuenta, TipoMovimiento};

    /// Prepara una cuenta y un gasto original de 100 USD.
    fn preparar_libro(almacen: &mut AlmacenEventosMemoria) {
        almacen
            .guardar(EventoLibro {
                id: "e-cuenta".to_string(),
                momento: "2026-10-20T10:00:00Z".to_string(),
                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::CuentaCreada(CuentaCreada {
                    cuenta_id: "cuenta-1".to_string(),
                    nombre: "Banco".to_string(),
                    tipo: TipoCuenta::Banco,
                    moneda: "USD".to_string(),
                    saldo_inicial: "1000.00".to_string(),
                }),
            })
            .unwrap();

        almacen
            .guardar(EventoLibro {
                id: "e-mov".to_string(),
                momento: "2026-10-20T11:00:00Z".to_string(),
                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "mov-1".to_string(),
                    cuenta_id: "cuenta-1".to_string(),
                    tipo: TipoMovimiento::Gasto,
                    monto: "100.00".to_string(),
                    fecha: "2026-10-20".to_string(),
                    categoria_id: "cat-alimentacion".to_string(),
                    nota: None,
                }),
            })
            .unwrap();
    }

    #[test]
    fn permite_corregir_un_movimiento_a_cero() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador =
            GeneradorIdsFalso::nuevo(vec!["ajuste-1".to_string(), "evento-ajuste-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let ajuste = {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "0".to_string(),
            })
            .unwrap()
        };

        assert_eq!(ajuste.monto_correcto().cantidad().to_string(), "0.00");

        // El gasto original era 100 USD, por lo que anularlo
        // completamente produce un ajuste de +100 al saldo.
        assert_eq!(ajuste.diferencia().cantidad().to_string(), "100.00");

        let eventos = almacen.listar().unwrap();

        assert!(eventos.iter().any(|evento| {
            matches!(
                &evento.datos,
                DatosEvento::MovimientoCorregido(datos)
                    if datos.movimiento_id == "mov-1"
                        && datos.monto_correcto == "0.00"
            )
        }));
    }

    #[test]
    fn corrige_un_movimiento_sin_modificar_el_original() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador =
            GeneradorIdsFalso::nuevo(vec!["ajuste-1".to_string(), "evento-ajuste-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let ajuste = {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "50.00".to_string(),
            })
            .unwrap()
        };

        assert_eq!(ajuste.monto_correcto().cantidad().to_string(), "50.00");

        // Reducir un gasto de 100 a 50 devuelve 50 al saldo.
        assert_eq!(ajuste.diferencia().cantidad().to_string(), "50.00");

        let eventos = almacen.listar().unwrap();

        // El movimiento original sigue existiendo.
        assert!(eventos.iter().any(|evento| {
            matches!(
                &evento.datos,
                DatosEvento::MovimientoRegistrado(datos)
                    if datos.movimiento_id == "mov-1"
            )
        }));

        // Y además existe un nuevo evento de corrección.
        assert!(eventos.iter().any(|evento| {
            matches!(
                &evento.datos,
                DatosEvento::MovimientoCorregido(datos)
                    if datos.movimiento_id == "mov-1"
            )
        }));
    }

    fn previsualizar(
        almacen: &mut AlmacenEventosMemoria,
        monto: &str,
    ) -> PrevisualizacionCorreccion {
        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");
        CorregirMovimiento::nuevo(almacen, &reloj, &generador, &dispositivo)
            .previsualizar(&SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: monto.to_string(),
            })
            .unwrap()
    }

    #[test]
    fn la_vista_previa_da_el_saldo_resultante_sin_guardar() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);
        let antes = almacen.listar().unwrap().len();

        // Saldo 1000 - 100 = 900. Bajar el gasto a 40 suma 60.
        let vista = previsualizar(&mut almacen, "40");
        assert_eq!(vista.diferencia, "60.00");
        assert_eq!(vista.saldo_actual, "900.00");
        assert_eq!(vista.saldo_resultante, "960.00");
        assert!(!vista.queda_negativo);
        assert_eq!(almacen.listar().unwrap().len(), antes);
    }

    #[test]
    fn la_vista_previa_avisa_si_el_saldo_queda_negativo() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let vista = previsualizar(&mut almacen, "1000.01");
        assert_eq!(vista.saldo_resultante, "-0.01");
        assert!(vista.queda_negativo);
    }

    #[test]
    fn la_vista_previa_rechaza_lo_mismo_que_ejecutar() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);
        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");
        let caso = CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

        let error = caso
            .previsualizar(&SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "100".to_string(),
            })
            .unwrap_err();
        assert!(matches!(
            error,
            ErrorCorregirMovimiento::Movimiento(ErrorMovimiento::MontoSinCambio)
        ));
    }

    #[test]
    fn segunda_correccion_parte_del_valor_vigente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![
            "ajuste-1".to_string(),
            "evento-ajuste-1".to_string(),
            "ajuste-2".to_string(),
            "evento-ajuste-2".to_string(),
        ]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "50.00".to_string(),
            })
            .unwrap();
        }

        let segundo = {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "80.00".to_string(),
            })
            .unwrap()
        };

        // Ya estaba corregido a 50.
        // Pasar de 50 a 80 en un gasto resta 30 al saldo.
        assert_eq!(segundo.diferencia().cantidad().to_string(), "-30.00");
    }

    #[test]
    fn rechaza_movimiento_inexistente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-no-existe".to_string(),
                monto_correcto: "50.00".to_string(),
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("movimiento"));
    }

    #[test]
    fn rechaza_corregir_un_gasto_de_grupo_sin_agregar_eventos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);
        almacen
            .guardar(EventoLibro {
                id: "evento-grupo".to_string(),
                momento: "2026-10-20T11:30:00Z".to_string(),
                dispositivo_origen: "test".to_string(),
                datos: DatosEvento::GastoDeGrupoAplicado(dominio::libro::GastoDeGrupoAplicado {
                    origen_id: "cambio-grupo-1".to_string(),
                    cuenta_id: "cuenta-1".to_string(),
                    grupo_id: "grupo-1".to_string(),
                    categoria_id: "cat-otros-gastos".to_string(),
                    grupo_nombre: "Viaje".to_string(),
                    gasto_id: "gasto-1".to_string(),
                    concepto: "Cena".to_string(),
                    monto: "20.00".to_string(),
                    fecha: "2026-10-20".to_string(),
                    con_residuo: false,
                }),
            })
            .unwrap();
        let numero_eventos = almacen.listar().unwrap().len();
        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");
        let generador = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo)
            .ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "cambio-grupo-1".to_string(),
                monto_correcto: "10.00".to_string(),
            })
            .unwrap_err();

        assert!(matches!(
            error,
            ErrorCorregirMovimiento::MovimientoDeGrupo { .. }
        ));
        assert_eq!(almacen.listar().unwrap().len(), numero_eventos);
    }

    #[test]
    fn rechaza_monto_correcto_negativo() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["ajuste-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "-10.00".to_string(),
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("monto"));
    }

    #[test]
    fn rechaza_monto_correcto_con_demasiados_decimales() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        preparar_libro(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-20T12:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["ajuste-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso =
                CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar(SolicitudCorregirMovimiento {
                movimiento_id: "mov-1".to_string(),
                monto_correcto: "50.005".to_string(),
            })
            .unwrap_err()
        };

        assert_eq!(error.campo(), Some("monto"));
    }
}
