use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::cambio::catalogo_de_fabrica;
use dominio::libro::{Cuenta, ErrorCuenta, ErrorMovimiento, Fecha, IdMovimiento, Movimiento};

use super::categorias::{categorias_de_fabrica, tipo_desde_codigo};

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

/// Errores que pueden ocurrir al registrar un movimiento.
#[derive(Debug)]
pub enum ErrorRegistrarMovimiento<E> {
    CuentaNoExiste { cuenta_id: String },
    CategoriaNoExiste { categoria_id: String },
    TipoDesconocido { tipo: String },
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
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

            Self::Almacen(_) => None,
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

    /// Valida el movimiento mediante el dominio y registra
    /// un evento MovimientoRegistrado en el libro.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudRegistrarMovimiento,
    ) -> Result<Movimiento, ErrorRegistrarMovimiento<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorRegistrarMovimiento::Almacen)?;

        let catalogo = catalogo_de_fabrica();

        // Busca el evento con el que fue creada la cuenta seleccionada.
        let evento_cuenta = eventos
            .iter()
            .find_map(|evento| match &evento.datos {
                DatosEvento::CuentaCreada(datos) if datos.cuenta_id == solicitud.cuenta_id => {
                    Some(datos)
                }

                _ => None,
            })
            .ok_or_else(|| ErrorRegistrarMovimiento::CuentaNoExiste {
                cuenta_id: solicitud.cuenta_id.clone(),
            })?;

        let cuenta = Cuenta::desde_evento(evento_cuenta, &catalogo)
            .map_err(ErrorRegistrarMovimiento::Cuenta)?;

        let tipo = tipo_desde_codigo(&solicitud.tipo).ok_or_else(|| {
            ErrorRegistrarMovimiento::TipoDesconocido {
                tipo: solicitud.tipo.clone(),
            }
        })?;

        // Las categorías disponibles son las incluidas de fábrica
        // más las creadas por el usuario.
        let mut categorias = categorias_de_fabrica();

        categorias.extend(eventos.iter().filter_map(|evento| match &evento.datos {
            DatosEvento::CategoriaCreada(datos) => {
                Some(dominio::libro::Categoria::desde_evento(datos))
            }

            _ => None,
        }));

        let categoria = categorias
            .iter()
            .find(|categoria| categoria.id().valor() == solicitud.categoria_id)
            .ok_or_else(|| ErrorRegistrarMovimiento::CategoriaNoExiste {
                categoria_id: solicitud.categoria_id.clone(),
            })?;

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
            categoria,
            hoy,
        )
        .map_err(ErrorRegistrarMovimiento::Movimiento)?;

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

        Ok(movimiento)
    }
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
}
