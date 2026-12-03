use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

use crate::puertos::{
    AlmacenEventos, CuentaDeGrupo, DatosEvento, EventoLibro, GeneradorIds,
    IdentificadorDispositivo, LoteDeCambios, PendienteDeAplicar,
};
use dominio::{
    cambio::{ErrorMonto, Monto},
    libro::{
        Cuenta, ErrorCuenta, ErrorMovimiento, GastoDeGrupoAplicado, Movimiento, buscar_moneda,
    },
};

const TIPO_PARTE_GASTO: &str = "ParteDeGastoDeGrupo";
const NAMESPACE_PARTES_GRUPO: Uuid = Uuid::from_u128(0x9e7d_5d43_9bb7_4a1f_8c3d_69d4_2860_0a71);
const DISPOSITIVO_ORIGEN_PARTES_GRUPO: &str = "cuentas-claras-servidor";

#[derive(Debug, Clone, PartialEq)]
pub struct CambioSincronizado {
    pub id: String,
    pub tipo: String,
    pub datos: Value,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumenCambios {
    pub aplicados: u32,
    pub pendientes: u32,
    pub ignorados: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
/// Solo falla si no se puede leer o guardar el libro. Un cambio que no se
/// puede aplicar queda pendiente o se ignora, nunca detiene el lote.
pub enum ErrorAplicarCambios<E> {
    #[error("No se pudieron leer o guardar los cambios del libro.")]
    Almacen(E),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoElegirCuentaGrupo {
    pub cuenta_id: String,
    pub aplicados: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorElegirCuentaGrupo<E> {
    #[error("El grupo es obligatorio.")]
    GrupoInvalido,
    #[error("La moneda del grupo no es válida.")]
    MonedaGrupoInvalida,
    #[error("La cuenta no existe o no está activa.")]
    CuentaNoExiste,
    #[error("La cuenta debe tener la misma moneda del grupo.")]
    MonedaIncompatible,
    #[error("Los datos de un gasto pendiente no son válidos.")]
    PendienteInvalido,
    #[error("La cuenta elegida no coincide con la moneda de un gasto pendiente.")]
    MonedaPendienteIncompatible,
    #[error(transparent)]
    Cuenta(#[from] ErrorCuenta),
    #[error(transparent)]
    Movimiento(#[from] ErrorMovimiento),
    #[error(transparent)]
    Monto(#[from] ErrorMonto),
    #[error("No se pudieron leer o guardar los cambios del libro.")]
    Almacen(E),
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorObtenerCuentaGrupo<E> {
    #[error("El grupo es obligatorio.")]
    GrupoInvalido,
    #[error("No se pudo leer la cuenta elegida para el grupo.")]
    Almacen(E),
}

#[derive(Debug, Deserialize)]
struct DatosParteGasto {
    grupo_id: String,
    grupo_nombre: String,
    gasto_id: String,
    concepto: String,
    fecha: String,
    moneda: String,
    monto: String,
    con_residuo: bool,
}

impl DatosParteGasto {
    fn evento(&self, origen_id: &str, cuenta_id: &str, categoria_id: &str) -> GastoDeGrupoAplicado {
        GastoDeGrupoAplicado {
            origen_id: origen_id.to_string(),
            cuenta_id: cuenta_id.to_string(),
            grupo_id: self.grupo_id.clone(),
            categoria_id: categoria_id.to_string(),
            grupo_nombre: self.grupo_nombre.clone(),
            gasto_id: self.gasto_id.clone(),
            concepto: self.concepto.clone(),
            monto: self.monto.clone(),
            fecha: self.fecha.clone(),
            con_residuo: self.con_residuo,
        }
    }
}

/// Convierte los cambios remotos a eventos o pendientes y persiste el lote
/// junto al cursor en una única transacción del almacén.
pub struct AplicarCambios;

impl AplicarCambios {
    pub fn ejecutar<A, G, D>(
        almacen: &mut A,
        cambios: &[CambioSincronizado],
        nuevo_cursor: i64,
        sincronizado_en: &str,
        _generador_ids: &G,
        _dispositivo: &D,
    ) -> Result<ResumenCambios, ErrorAplicarCambios<A::Error>>
    where
        A: AlmacenEventos,
        G: GeneradorIds,
        D: IdentificadorDispositivo,
    {
        let eventos = almacen.listar().map_err(ErrorAplicarCambios::Almacen)?;
        let mut ids_eventos: HashSet<String> =
            eventos.iter().map(|evento| evento.id.clone()).collect();
        let mut origenes_vistos: HashSet<String> = eventos
            .iter()
            .filter_map(|evento| evento.datos.origen_id().map(str::to_string))
            .collect();
        let pendientes = almacen
            .listar_pendientes()
            .map_err(ErrorAplicarCambios::Almacen)?;
        origenes_vistos.extend(
            pendientes
                .iter()
                .map(|pendiente| pendiente.origen_id.clone()),
        );

        let monedas = monedas_disponibles(&eventos);
        let mut lote = LoteDeCambios {
            nuevo_cursor,
            sincronizado_en: Some(sincronizado_en.to_string()),
            ..LoteDeCambios::default()
        };
        let mut resumen = ResumenCambios::default();

        for cambio in cambios {
            if cambio.tipo != TIPO_PARTE_GASTO {
                resumen.ignorados += 1;
                continue;
            }
            let id_evento = id_evento_parte_grupo(&cambio.id);
            if ids_eventos.contains(&id_evento) || origenes_vistos.contains(&cambio.id) {
                resumen.ignorados += 1;
                continue;
            }

            // Un cambio que no se puede usar nunca detiene la sincronización:
            // si abortara, el cursor no avanzaría y el mismo lote fallaría en
            // cada intento.
            let Ok(parte) = parsear_parte(&cambio.datos) else {
                // Mal formado: no hay nada que aplicar ni que mostrar.
                resumen.ignorados += 1;
                continue;
            };
            if !monto_positivo(&parte.monto) {
                // Una parte de 0.00 (por ejemplo, 0.01 entre tres) no mueve
                // ninguna cuenta.
                resumen.ignorados += 1;
                continue;
            }

            let categoria_id = almacen
                .categoria_de_grupo(&parte.grupo_id)
                .map_err(ErrorAplicarCambios::Almacen)?
                .unwrap_or_else(|| "cat-otros-gastos".to_string());
            let cuenta_id = almacen
                .cuenta_de_grupo(&parte.grupo_id)
                .map_err(ErrorAplicarCambios::Almacen)?;
            let aplicable = cuenta_id.and_then(|cuenta_id| {
                movimiento_en_cuenta(
                    &eventos,
                    &monedas,
                    &cuenta_id,
                    &cambio.id,
                    &parte,
                    &categoria_id,
                )
            });

            match aplicable {
                Some(datos_evento) => {
                    ids_eventos.insert(id_evento.clone());
                    origenes_vistos.insert(cambio.id.clone());
                    lote.eventos_nuevos
                        .push(evento_local(id_evento, datos_evento));
                    resumen.aplicados += 1;
                }
                // Sin cuenta elegida, o la cuenta no puede recibirlo (moneda
                // que este dispositivo no conoce, cuenta de otra moneda o que
                // ya no existe): queda pendiente y se ve en la app.
                None => {
                    origenes_vistos.insert(cambio.id.clone());
                    lote.pendientes_nuevos.push(PendienteDeAplicar {
                        origen_id: cambio.id.clone(),
                        grupo_id: parte.grupo_id,
                        datos: cambio.datos.to_string(),
                        llegada: sincronizado_en.to_string(),
                    });
                    resumen.pendientes += 1;
                }
            }
        }

        almacen
            .aplicar_lote_de_cambios(lote)
            .map_err(ErrorAplicarCambios::Almacen)?;
        Ok(resumen)
    }
}

/// Guarda localmente la cuenta del grupo y aplica todos sus pendientes,
/// guardando la elección, los eventos y su resolución atómicamente.
pub struct ElegirCuentaDeGrupo;

impl ElegirCuentaDeGrupo {
    pub fn ejecutar<A, G, D>(
        almacen: &mut A,
        grupo_id: &str,
        moneda_grupo: &str,
        cuenta_id: &str,
        _ahora: &str,
        _generador_ids: &G,
        _dispositivo: &D,
    ) -> Result<ResultadoElegirCuentaGrupo, ErrorElegirCuentaGrupo<A::Error>>
    where
        A: AlmacenEventos,
        G: GeneradorIds,
        D: IdentificadorDispositivo,
    {
        if grupo_id.trim().is_empty() {
            return Err(ErrorElegirCuentaGrupo::GrupoInvalido);
        }

        let eventos = almacen.listar().map_err(ErrorElegirCuentaGrupo::Almacen)?;
        let monedas = monedas_disponibles(&eventos);
        let moneda_grupo = buscar_moneda(&monedas, moneda_grupo)
            .map_err(|_| ErrorElegirCuentaGrupo::MonedaGrupoInvalida)?;
        let cuenta = reconstruir_cuenta(&eventos, &monedas, cuenta_id)
            .map_err(mapear_error_cuenta_grupo::<A::Error>)?
            .ok_or(ErrorElegirCuentaGrupo::CuentaNoExiste)?;

        if cuenta.moneda() != &moneda_grupo {
            return Err(ErrorElegirCuentaGrupo::MonedaIncompatible);
        }

        let pendientes = almacen
            .listar_pendientes()
            .map_err(ErrorElegirCuentaGrupo::Almacen)?;
        let eventos_existentes = almacen.listar().map_err(ErrorElegirCuentaGrupo::Almacen)?;
        let mut ya_aplicados: HashSet<String> = eventos_existentes
            .iter()
            .map(|evento| evento.id.clone())
            .collect();
        ya_aplicados.extend(
            eventos_existentes
                .iter()
                .filter_map(|evento| evento.datos.origen_id().map(str::to_string)),
        );
        let mut lote = LoteDeCambios {
            nuevo_cursor: almacen
                .cursor_sincronizacion()
                .map_err(ErrorElegirCuentaGrupo::Almacen)?,
            sincronizado_en: None,
            cuentas_por_grupo_actualizadas: vec![CuentaDeGrupo {
                grupo_id: grupo_id.to_string(),
                cuenta_id: cuenta_id.to_string(),
            }],
            ..LoteDeCambios::default()
        };
        let mut aplicados = 0;

        for pendiente in pendientes
            .iter()
            .filter(|pendiente| pendiente.grupo_id == grupo_id)
        {
            let id_evento = id_evento_parte_grupo(&pendiente.origen_id);
            if ya_aplicados.contains(&id_evento) || ya_aplicados.contains(&pendiente.origen_id) {
                lote.ids_pendientes_resueltos
                    .push(pendiente.origen_id.clone());
                continue;
            }

            let valor: Value = serde_json::from_str(&pendiente.datos)
                .map_err(|_| ErrorElegirCuentaGrupo::PendienteInvalido)?;
            let parte =
                parsear_parte(&valor).map_err(|_| ErrorElegirCuentaGrupo::PendienteInvalido)?;
            if parte.grupo_id != grupo_id {
                return Err(ErrorElegirCuentaGrupo::PendienteInvalido);
            }
            if !cuenta.moneda().codigo().eq_ignore_ascii_case(&parte.moneda) {
                return Err(ErrorElegirCuentaGrupo::MonedaPendienteIncompatible);
            }

            let categoria_id = almacen
                .categoria_de_grupo(grupo_id)
                .map_err(ErrorElegirCuentaGrupo::Almacen)?
                .unwrap_or_else(|| "cat-otros-gastos".to_string());
            let datos_evento = parte.evento(&pendiente.origen_id, cuenta_id, &categoria_id);
            Movimiento::desde_gasto_de_grupo(&datos_evento, &cuenta)
                .map_err(ErrorElegirCuentaGrupo::Movimiento)?;
            lote.eventos_nuevos
                .push(evento_local(id_evento.clone(), datos_evento));
            ya_aplicados.insert(id_evento);
            ya_aplicados.insert(pendiente.origen_id.clone());
            lote.ids_pendientes_resueltos
                .push(pendiente.origen_id.clone());
            aplicados += 1;
        }

        almacen
            .aplicar_lote_de_cambios(lote)
            .map_err(ErrorElegirCuentaGrupo::Almacen)?;
        Ok(ResultadoElegirCuentaGrupo {
            cuenta_id: cuenta_id.to_string(),
            aplicados,
        })
    }
}

pub struct ObtenerCuentaDeGrupo;

impl ObtenerCuentaDeGrupo {
    pub fn ejecutar<A: AlmacenEventos>(
        almacen: &A,
        grupo_id: &str,
    ) -> Result<Option<String>, ErrorObtenerCuentaGrupo<A::Error>> {
        if grupo_id.trim().is_empty() {
            return Err(ErrorObtenerCuentaGrupo::GrupoInvalido);
        }
        almacen
            .cuenta_de_grupo(grupo_id)
            .map_err(ErrorObtenerCuentaGrupo::Almacen)
    }
}

fn parsear_parte(datos: &Value) -> Result<DatosParteGasto, ()> {
    let parte: DatosParteGasto = serde_json::from_value(datos.clone()).map_err(|_| ())?;
    if parte.grupo_id.is_empty()
        || parte.grupo_nombre.trim().is_empty()
        || parte.gasto_id.is_empty()
        || parte.concepto.trim().is_empty()
        || parte.fecha.is_empty()
        || parte.moneda.is_empty()
    {
        return Err(());
    }
    Ok(parte)
}

fn reconstruir_cuenta(
    eventos: &[EventoLibro],
    monedas: &[dominio::cambio::Moneda],
    cuenta_id: &str,
) -> Result<Option<Cuenta>, ErrorCuenta> {
    eventos
        .iter()
        .find_map(|evento| match &evento.datos {
            DatosEvento::CuentaCreada(datos) if datos.cuenta_id == cuenta_id => Some(datos),
            _ => None,
        })
        .map(|datos| Cuenta::desde_evento(datos, monedas))
        .transpose()
}

fn evento_local(id: String, datos: GastoDeGrupoAplicado) -> EventoLibro {
    EventoLibro {
        // El servidor no envía un timestamp de registro con la parte. La
        // fecha del gasto y un origen fijo producen los mismos metadatos en
        // todos los dispositivos, además del mismo id derivado.
        id,
        momento: format!("{}T00:00:00Z", datos.fecha),
        dispositivo_origen: DISPOSITIVO_ORIGEN_PARTES_GRUPO.to_string(),
        datos: DatosEvento::GastoDeGrupoAplicado(datos),
    }
}

fn id_evento_parte_grupo(origen_id: &str) -> String {
    Uuid::new_v5(&NAMESPACE_PARTES_GRUPO, origen_id.as_bytes()).to_string()
}

fn monedas_disponibles(eventos: &[EventoLibro]) -> Vec<dominio::cambio::Moneda> {
    let mut monedas = dominio::cambio::catalogo_de_fabrica();
    for evento in eventos {
        if let DatosEvento::MonedaCreada(datos) = &evento.datos
            && !monedas.iter().any(|moneda| moneda.codigo() == datos.codigo)
        {
            monedas.push(dominio::cambio::Moneda::desde_evento(datos));
        }
    }
    monedas
}

/// El monto de la parte es un decimal mayor que cero.
fn monto_positivo(monto: &str) -> bool {
    monto
        .trim()
        .parse::<rust_decimal::Decimal>()
        .is_ok_and(|valor| valor > rust_decimal::Decimal::ZERO)
}

/// El evento local de la parte, si la cuenta elegida puede recibirla.
fn movimiento_en_cuenta(
    eventos: &[EventoLibro],
    monedas: &[dominio::cambio::Moneda],
    cuenta_id: &str,
    origen_id: &str,
    parte: &DatosParteGasto,
    categoria_id: &str,
) -> Option<GastoDeGrupoAplicado> {
    let cuenta = reconstruir_cuenta(eventos, monedas, cuenta_id).ok()??;
    let moneda = buscar_moneda(monedas, &parte.moneda).ok()?;
    if cuenta.moneda() != &moneda {
        return None;
    }
    Monto::desde_texto(&parte.monto, &moneda).ok()?;
    let datos_evento = parte.evento(origen_id, cuenta_id, categoria_id);
    Movimiento::desde_gasto_de_grupo(&datos_evento, &cuenta).ok()?;
    Some(datos_evento)
}

fn mapear_error_cuenta_grupo<E>(error: ErrorCuenta) -> ErrorElegirCuentaGrupo<E> {
    ErrorElegirCuentaGrupo::Cuenta(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        casos_uso::{ListarCuentas, ResultadoListarCuentas},
        fakes::{AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso},
        puertos::DatosEvento,
    };
    use dominio::libro::{CuentaCreada, TipoCuenta};
    use serde_json::json;

    const AHORA: &str = "2026-11-21T12:00:00Z";

    fn parte(id: &str, grupo: &str, monto: &str) -> CambioSincronizado {
        CambioSincronizado {
            id: id.to_string(),
            tipo: TIPO_PARTE_GASTO.to_string(),
            datos: json!({
                "grupo_id": grupo,
                "grupo_nombre": "Viaje",
                "gasto_id": format!("gasto-{id}"),
                "concepto": "Cena",
                "fecha": "2026-11-21",
                "moneda": "USD",
                "monto": monto,
                "con_residuo": false
            }),
        }
    }

    fn cuenta(almacen: &mut AlmacenEventosMemoria, saldo: &str) {
        almacen
            .guardar(EventoLibro {
                id: "evento-cuenta".to_string(),
                momento: AHORA.to_string(),
                dispositivo_origen: "test".to_string(),
                datos: DatosEvento::CuentaCreada(CuentaCreada {
                    cuenta_id: "cuenta-1".to_string(),
                    nombre: "Principal".to_string(),
                    tipo: TipoCuenta::Banco,
                    moneda: "USD".to_string(),
                    saldo_inicial: saldo.to_string(),
                }),
            })
            .unwrap();
    }

    fn ids(cantidad: usize) -> GeneradorIdsFalso {
        GeneradorIdsFalso::nuevo(
            (0..cantidad)
                .map(|n| format!("evento-generado-{n}"))
                .collect(),
        )
    }

    #[test]
    fn la_misma_parte_crea_el_mismo_evento_en_dispositivos_distintos() {
        let mut laptop = AlmacenEventosMemoria::nuevo();
        let mut telefono = AlmacenEventosMemoria::nuevo();
        cuenta(&mut laptop, "200.00");
        cuenta(&mut telefono, "200.00");
        laptop.asignar_categoria_a_grupo("grupo-1", Some("cat-alimentacion"));
        telefono.asignar_categoria_a_grupo("grupo-1", Some("cat-alimentacion"));
        let dispositivo_laptop = IdentificadorDispositivoFalso::nuevo("laptop");
        let dispositivo_telefono = IdentificadorDispositivoFalso::nuevo("telefono");
        let ids_laptop = ids(0);
        let ids_telefono = ids(0);

        ElegirCuentaDeGrupo::ejecutar(
            &mut laptop,
            "grupo-1",
            "USD",
            "cuenta-1",
            AHORA,
            &ids_laptop,
            &dispositivo_laptop,
        )
        .unwrap();
        ElegirCuentaDeGrupo::ejecutar(
            &mut telefono,
            "grupo-1",
            "USD",
            "cuenta-1",
            AHORA,
            &ids_telefono,
            &dispositivo_telefono,
        )
        .unwrap();

        let cambio = parte("cambio-compartido", "grupo-1", "25.00");
        AplicarCambios::ejecutar(
            &mut laptop,
            std::slice::from_ref(&cambio),
            1,
            AHORA,
            &ids_laptop,
            &dispositivo_laptop,
        )
        .unwrap();
        AplicarCambios::ejecutar(
            &mut telefono,
            &[cambio],
            1,
            AHORA,
            &ids_telefono,
            &dispositivo_telefono,
        )
        .unwrap();

        let evento_laptop = laptop
            .listar()
            .unwrap()
            .into_iter()
            .find(|evento| matches!(evento.datos, DatosEvento::GastoDeGrupoAplicado(_)))
            .unwrap();
        let evento_telefono = telefono
            .listar()
            .unwrap()
            .into_iter()
            .find(|evento| matches!(evento.datos, DatosEvento::GastoDeGrupoAplicado(_)))
            .unwrap();
        assert_eq!(evento_laptop, evento_telefono);
        let DatosEvento::GastoDeGrupoAplicado(gasto) = &evento_laptop.datos else {
            panic!("se esperaba un gasto de grupo aplicado");
        };
        assert_eq!(gasto.categoria_id, "cat-alimentacion");
        assert_ne!(evento_laptop.id, "cambio-compartido");
        assert!(uuid::Uuid::parse_str(&evento_laptop.id).is_ok());

        let informe = laptop.importar_eventos(vec![evento_telefono]).unwrap();
        assert_eq!(informe.nuevos, 0);
        assert_eq!(informe.existentes, 1);
        assert!(informe.rechazados.is_empty());
        assert_eq!(
            laptop
                .listar()
                .unwrap()
                .iter()
                .filter(|evento| matches!(evento.datos, DatosEvento::GastoDeGrupoAplicado(_)))
                .count(),
            1
        );
    }

    #[test]
    fn reaplicar_el_mismo_lote_y_reiniciar_cursor_no_duplica() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let cambios = [parte("cambio-1", "grupo-1", "33.33")];
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(2);

        let primero =
            AplicarCambios::ejecutar(&mut almacen, &cambios, 7, AHORA, &generador, &dispositivo)
                .unwrap();
        assert_eq!(primero.aplicados, 0);
        assert_eq!(primero.pendientes, 1);
        let segundo =
            AplicarCambios::ejecutar(&mut almacen, &cambios, 7, AHORA, &generador, &dispositivo)
                .unwrap();
        assert_eq!(segundo.ignorados, 1);

        almacen
            .aplicar_lote_de_cambios(LoteDeCambios::default())
            .unwrap();
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 0);

        let tercero =
            AplicarCambios::ejecutar(&mut almacen, &cambios, 7, AHORA, &generador, &dispositivo)
                .unwrap();
        assert_eq!(tercero.ignorados, 1);
        assert_eq!(almacen.listar_pendientes().unwrap().len(), 1);
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 7);
    }

    #[test]
    fn al_resolver_un_pendiente_usa_la_categoria_elegida_para_el_grupo() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(0);
        let cambio = parte("cambio-pendiente", "grupo-1", "25.00");

        let resultado =
            AplicarCambios::ejecutar(&mut almacen, &[cambio], 1, AHORA, &generador, &dispositivo)
                .unwrap();
        assert_eq!(resultado.pendientes, 1);
        almacen.asignar_categoria_a_grupo("grupo-1", Some("cat-transporte"));

        let resultado = ElegirCuentaDeGrupo::ejecutar(
            &mut almacen,
            "grupo-1",
            "USD",
            "cuenta-1",
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();
        assert_eq!(resultado.aplicados, 1);

        let eventos = almacen.listar().unwrap();
        let DatosEvento::GastoDeGrupoAplicado(gasto) = &eventos
            .iter()
            .find(|evento| matches!(evento.datos, DatosEvento::GastoDeGrupoAplicado(_)))
            .unwrap()
            .datos
        else {
            panic!("se esperaba un gasto de grupo aplicado");
        };
        assert_eq!(gasto.categoria_id, "cat-transporte");
    }

    #[test]
    fn al_reiniciar_el_cursor_no_reaplica_un_gasto_ya_aplicado() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(3);

        ElegirCuentaDeGrupo::ejecutar(
            &mut almacen,
            "grupo-1",
            "USD",
            "cuenta-1",
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();

        let cambio = parte("cambio-ya-aplicado", "grupo-1", "33.33");
        let primero = AplicarCambios::ejecutar(
            &mut almacen,
            std::slice::from_ref(&cambio),
            7,
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();
        assert_eq!(primero.aplicados, 1);
        let eventos = almacen.listar().unwrap();
        let DatosEvento::GastoDeGrupoAplicado(gasto) = &eventos
            .iter()
            .find(|evento| matches!(evento.datos, DatosEvento::GastoDeGrupoAplicado(_)))
            .unwrap()
            .datos
        else {
            panic!("se esperaba un gasto de grupo aplicado");
        };
        assert_eq!(gasto.categoria_id, "cat-otros-gastos");
        assert_eq!(
            ListarCuentas::nuevo(&almacen).ejecutar().unwrap().cuentas[0].saldo,
            "166.67"
        );

        almacen
            .aplicar_lote_de_cambios(LoteDeCambios::default())
            .unwrap();
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 0);

        let repetido =
            AplicarCambios::ejecutar(&mut almacen, &[cambio], 7, AHORA, &generador, &dispositivo)
                .unwrap();

        assert_eq!(repetido.ignorados, 1);
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 7);
        assert_eq!(
            almacen
                .listar()
                .unwrap()
                .iter()
                .filter(|evento| matches!(evento.datos, DatosEvento::GastoDeGrupoAplicado(_)))
                .count(),
            1
        );
        assert_eq!(
            ListarCuentas::nuevo(&almacen).ejecutar().unwrap().cuentas[0].saldo,
            "166.67"
        );
    }

    #[test]
    fn ignora_tipos_desconocidos_y_avanza_cursor() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(0);
        let cambio = CambioSincronizado {
            id: "cambio-desconocido".to_string(),
            tipo: "TipoNuevo".to_string(),
            datos: Value::Null,
        };

        let resumen =
            AplicarCambios::ejecutar(&mut almacen, &[cambio], 9, AHORA, &generador, &dispositivo)
                .unwrap();

        assert_eq!(resumen.ignorados, 1);
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 9);
    }

    #[test]
    fn la_cuenta_elegida_aplica_los_pendientes_y_los_siguientes_cambios() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(5);

        AplicarCambios::ejecutar(
            &mut almacen,
            &[parte("cambio-1", "grupo-1", "33.33")],
            1,
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();

        let eleccion = ElegirCuentaDeGrupo::ejecutar(
            &mut almacen,
            "grupo-1",
            "USD",
            "cuenta-1",
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();
        assert_eq!(eleccion.aplicados, 1);
        assert_eq!(
            ObtenerCuentaDeGrupo::ejecutar(&almacen, "grupo-1").unwrap(),
            Some("cuenta-1".to_string())
        );
        assert!(almacen.listar_pendientes().unwrap().is_empty());

        let saldo_intermedio = ListarCuentas::nuevo(&almacen).ejecutar().unwrap();
        assert_eq!(saldo_intermedio.cuentas[0].saldo, "166.67");
        let detalle = crate::casos_uso::DetalleCuenta::nuevo(&almacen)
            .ejecutar("cuenta-1")
            .unwrap();
        assert_eq!(detalle.total_gastos, "33.33");
        assert!(detalle.movimientos.iter().any(|movimiento| {
            movimiento.categoria == "Viaje · Cena" && movimiento.nota.is_none()
        }));
        let reloj = crate::fakes::RelojFalso::nuevo(AHORA);
        let patrimonio = crate::casos_uso::ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar("2026-11-21")
            .unwrap();
        assert_eq!(patrimonio.cuentas[0].saldo, "166.67");

        let repetido = AplicarCambios::ejecutar(
            &mut almacen,
            &[parte("cambio-1", "grupo-1", "33.33")],
            1,
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();
        assert_eq!(repetido.ignorados, 1);

        let resumen = AplicarCambios::ejecutar(
            &mut almacen,
            &[parte("cambio-2", "grupo-1", "15.00")],
            2,
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();
        assert_eq!(resumen.aplicados, 1);

        let resultado: ResultadoListarCuentas = ListarCuentas::nuevo(&almacen).ejecutar().unwrap();
        assert_eq!(resultado.cuentas[0].saldo, "151.67");
    }

    #[test]
    fn una_cuenta_de_otra_moneda_no_se_puede_elegir() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(0);

        let error = ElegirCuentaDeGrupo::ejecutar(
            &mut almacen,
            "grupo-1",
            "VES",
            "cuenta-1",
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap_err();
        assert!(matches!(error, ErrorElegirCuentaGrupo::MonedaIncompatible));
        assert_eq!(almacen.cuenta_de_grupo("grupo-1").unwrap(), None);
    }

    fn con_moneda(mut cambio: CambioSincronizado, moneda: &str) -> CambioSincronizado {
        cambio.datos["moneda"] = json!(moneda);
        cambio
    }

    fn elegir_cuenta_usd(
        almacen: &mut AlmacenEventosMemoria,
        generador: &GeneradorIdsFalso,
        dispositivo: &IdentificadorDispositivoFalso,
    ) {
        ElegirCuentaDeGrupo::ejecutar(
            almacen,
            "grupo-1",
            "USD",
            "cuenta-1",
            AHORA,
            generador,
            dispositivo,
        )
        .unwrap();
    }

    #[test]
    fn un_cambio_que_no_se_puede_usar_no_traba_el_lote() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(5);
        elegir_cuenta_usd(&mut almacen, &generador, &dispositivo);

        let mal_formado = CambioSincronizado {
            id: "cambio-roto".to_string(),
            tipo: TIPO_PARTE_GASTO.to_string(),
            datos: json!({ "grupo_id": "grupo-1" }),
        };
        let cambios = [
            mal_formado,
            parte("cambio-cero", "grupo-1", "0.00"),
            con_moneda(parte("cambio-gbp", "grupo-2", "10.00"), "GBP"),
            parte("cambio-bueno", "grupo-1", "20.00"),
        ];

        let resumen =
            AplicarCambios::ejecutar(&mut almacen, &cambios, 12, AHORA, &generador, &dispositivo)
                .unwrap();

        assert_eq!(
            resumen,
            ResumenCambios {
                aplicados: 1,
                pendientes: 1,
                ignorados: 2,
            }
        );
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 12);
        assert_eq!(
            ListarCuentas::nuevo(&almacen).ejecutar().unwrap().cuentas[0].saldo,
            "180.00"
        );
        let pendientes = almacen.listar_pendientes().unwrap();
        assert_eq!(pendientes.len(), 1);
        assert_eq!(pendientes[0].origen_id, "cambio-gbp");
    }

    #[test]
    fn una_parte_que_la_cuenta_elegida_no_puede_recibir_queda_pendiente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        cuenta(&mut almacen, "200.00");
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");
        let generador = ids(3);
        elegir_cuenta_usd(&mut almacen, &generador, &dispositivo);

        let resumen = AplicarCambios::ejecutar(
            &mut almacen,
            &[con_moneda(parte("cambio-eur", "grupo-1", "10.00"), "EUR")],
            3,
            AHORA,
            &generador,
            &dispositivo,
        )
        .unwrap();

        assert_eq!(resumen.pendientes, 1);
        assert_eq!(almacen.cursor_sincronizacion().unwrap(), 3);
        assert_eq!(
            ListarCuentas::nuevo(&almacen).ejecutar().unwrap().cuentas[0].saldo,
            "200.00"
        );
    }
}
