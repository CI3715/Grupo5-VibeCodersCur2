use crate::puertos::{AlmacenEventos, DatosEvento};

use dominio::cambio::{ErrorMonto, Monto};

use dominio::libro::{Ajuste, Cuenta, ErrorCuenta, ErrorMovimiento, Movimiento, calcular_saldo};

use super::monedas::monedas_disponibles;

/// Representación de una cuenta preparada para ser enviada
/// a las capas exteriores de la aplicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuentaListada {
    pub id: String,
    pub nombre: String,
    pub tipo: String,
    pub moneda: String,
    pub saldo: String,
}

/// Representa el total acumulado de las cuentas
/// que utilizan una misma moneda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtotalMoneda {
    pub moneda: String,
    pub total: String,
}

/// Resultado completo del caso de uso ListarCuentas.
///
/// Incluye las cuentas existentes y los subtotales
/// calculados de forma independiente por moneda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoListarCuentas {
    pub cuentas: Vec<CuentaListada>,
    pub subtotales: Vec<SubtotalMoneda>,
}

/// Errores que pueden ocurrir al reconstruir y listar las cuentas.
#[derive(Debug)]
pub enum ErrorListarCuentas<E> {
    Almacen(E),
    Cuenta(ErrorCuenta),
    Movimiento(ErrorMovimiento),
    Monto(ErrorMonto),
}

/// Caso de uso encargado de recuperar las cuentas
/// a partir del historial de eventos.
pub struct ListarCuentas<'a, A>
where
    A: AlmacenEventos,
{
    almacen: &'a A,
}

impl<'a, A> ListarCuentas<'a, A>
where
    A: AlmacenEventos,
{
    /// Construye el caso de uso utilizando un almacén de eventos.
    pub fn nuevo(almacen: &'a A) -> Self {
        Self { almacen }
    }

    /// Reconstruye las cuentas existentes y calcula
    /// sus subtotales separados por moneda.
    pub fn ejecutar(&self) -> Result<ResultadoListarCuentas, ErrorListarCuentas<A::Error>> {
        // Recupera los eventos guardados.
        let eventos = self.almacen.listar().map_err(ErrorListarCuentas::Almacen)?;

        let catalogo = monedas_disponibles(&eventos);

        // Del libro completo solamente seleccionamos los eventos
        // CuentaCreada para reconstruir las cuentas existentes.
        let cuentas: Vec<Cuenta> = eventos
            .iter()
            .filter_map(|evento| match &evento.datos {
                DatosEvento::CuentaCreada(datos) => Some(datos),
                _ => None,
            })
            .map(|datos| Cuenta::desde_evento(datos, &catalogo).map_err(ErrorListarCuentas::Cuenta))
            .collect::<Result<Vec<_>, _>>()?;

        // Cada cuenta se combina con su saldo actual reconstruido
        // a partir de movimientos y correcciones.
        let mut cuentas_con_saldo: Vec<(Cuenta, Monto)> = Vec::new();

        for cuenta in cuentas {
            let movimientos: Vec<Movimiento> = eventos
                .iter()
                .filter_map(|evento| match &evento.datos {
                    DatosEvento::MovimientoRegistrado(datos)
                        if datos.cuenta_id == cuenta.id().valor() =>
                    {
                        Some(Movimiento::desde_evento(datos, &cuenta))
                    }
                    DatosEvento::GastoDeGrupoAplicado(datos)
                        if datos.cuenta_id == cuenta.id().valor() =>
                    {
                        Some(Movimiento::desde_gasto_de_grupo(datos, &cuenta))
                    }
                    _ => None,
                })
                .map(|resultado| resultado.map_err(ErrorListarCuentas::Movimiento))
                .collect::<Result<Vec<_>, _>>()?;

            let ajustes: Vec<Ajuste> = eventos
                .iter()
                .filter_map(|evento| match &evento.datos {
                    DatosEvento::MovimientoCorregido(datos)
                        if datos.cuenta_id == cuenta.id().valor() =>
                    {
                        Some(datos)
                    }

                    _ => None,
                })
                .map(|datos| {
                    Ajuste::desde_evento(datos, &cuenta).map_err(ErrorListarCuentas::Movimiento)
                })
                .collect::<Result<Vec<_>, _>>()?;

            let composicion = calcular_saldo(&cuenta, &movimientos, &ajustes)
                .map_err(ErrorListarCuentas::Monto)?;

            cuentas_con_saldo.push((cuenta, composicion.saldo));
        }

        // Calcula subtotales por moneda.
        // Nunca se suman montos de monedas diferentes.
        let mut subtotales: Vec<(String, Monto)> = Vec::new();

        for (_, saldo) in &cuentas_con_saldo {
            let codigo = saldo.moneda().codigo().to_string();

            if let Some((_, total)) = subtotales.iter_mut().find(|(moneda, _)| moneda == &codigo) {
                *total = total.sumar(saldo).map_err(ErrorListarCuentas::Monto)?;
            } else {
                subtotales.push((codigo, saldo.clone()));
            }
        }

        // Convierte las cuentas del dominio al formato que necesita
        // la capa exterior / interfaz.
        let cuentas = cuentas_con_saldo
            .into_iter()
            .map(|(cuenta, saldo)| CuentaListada {
                id: cuenta.id().valor().to_string(),
                nombre: cuenta.nombre().to_string(),
                tipo: cuenta.tipo().codigo().to_string(),
                moneda: cuenta.moneda().codigo().to_string(),
                // A partir de Entrega 3 se muestra el saldo calculado
                // desde todo el historial de la cuenta.
                saldo: saldo.cantidad().to_string(),
            })
            .collect();

        // Los montos salen como String para no convertir dinero a f32/f64.
        let subtotales = subtotales
            .into_iter()
            .map(|(moneda, total)| SubtotalMoneda {
                moneda,
                total: total.cantidad().to_string(),
            })
            .collect();

        Ok(ResultadoListarCuentas {
            cuentas,
            subtotales,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::AlmacenEventosMemoria;
    use crate::puertos::{AlmacenEventos, EventoLibro};

    use dominio::libro::{CuentaCreada, MovimientoRegistrado, TipoCuenta, TipoMovimiento};

    fn evento(
        id_evento: &str,
        id_cuenta: &str,
        nombre: &str,
        moneda: &str,
        saldo: &str,
    ) -> EventoLibro {
        EventoLibro {
            id: id_evento.to_string(),
            momento: "2026-10-18T12:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-test".to_string(),
            datos: DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: id_cuenta.to_string(),
                nombre: nombre.to_string(),
                tipo: TipoCuenta::Banco,
                moneda: moneda.to_string(),
                saldo_inicial: saldo.to_string(),
            }),
        }
    }

    #[test]
    fn lista_cuentas_y_calcula_subtotales_por_moneda() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento("evento-1", "cuenta-1", "Banco USD", "USD", "100.00"))
            .unwrap();

        almacen
            .guardar(evento(
                "evento-2",
                "cuenta-2",
                "Efectivo USD",
                "USD",
                "50.00",
            ))
            .unwrap();

        almacen
            .guardar(evento(
                "evento-3",
                "cuenta-3",
                "Efectivo VES",
                "VES",
                "200.00",
            ))
            .unwrap();

        let caso_uso = ListarCuentas::nuevo(&almacen);

        let resultado = caso_uso.ejecutar().unwrap();

        assert_eq!(resultado.cuentas.len(), 3);

        assert_eq!(
            resultado.subtotales,
            vec![
                SubtotalMoneda {
                    moneda: "USD".to_string(),
                    total: "150.00".to_string(),
                },
                SubtotalMoneda {
                    moneda: "VES".to_string(),
                    total: "200.00".to_string(),
                },
            ]
        );
    }

    #[test]
    fn devuelve_lista_vacia_si_no_hay_cuentas() {
        let almacen = AlmacenEventosMemoria::nuevo();

        let caso_uso = ListarCuentas::nuevo(&almacen);

        let resultado = caso_uso.ejecutar().unwrap();

        assert!(resultado.cuentas.is_empty());
        assert!(resultado.subtotales.is_empty());
    }

    #[test]
    fn muestra_el_saldo_actual_incluyendo_movimientos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento("e-cuenta", "cuenta-1", "Banco", "USD", "100.00"))
            .unwrap();

        almacen
            .guardar(EventoLibro {
                id: "e-ingreso".to_string(),
                momento: "2026-10-20T12:00:00Z".to_string(),
                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "m-1".to_string(),
                    cuenta_id: "cuenta-1".to_string(),
                    tipo: TipoMovimiento::Ingreso,
                    monto: "50.00".to_string(),
                    fecha: "2026-10-20".to_string(),
                    categoria_id: "cat-salario".to_string(),
                    nota: None,
                }),
            })
            .unwrap();

        let resultado = ListarCuentas::nuevo(&almacen).ejecutar().unwrap();

        assert_eq!(resultado.cuentas.len(), 1);

        // El saldo mostrado debe incluir los movimientos,
        // no solamente el saldo inicial de la cuenta.
        assert_eq!(resultado.cuentas[0].saldo, "150.00");

        assert_eq!(resultado.subtotales[0].total, "150.00");
    }
}
