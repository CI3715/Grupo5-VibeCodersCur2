//! Implementación real del puerto [`AlmacenEventos`] (crate `aplicacion`)
//! sobre el almacén genérico de [`crate::sqlite_eventos`].
//!
//! Solo convierte entre `EventoLibro` (el evento tal como lo conoce
//! `aplicacion`, con `datos: CuentaCreada` ya tipado) y `EventoAlmacenado`
//! (la fila genérica de SQLite, con `datos` como texto JSON).

use aplicacion::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, InformeImportacion, LoteDeCambios, PendienteDeAplicar,
};

use dominio::cambio::MonedaCreada;

use dominio::libro::{
    CategoriaArchivada, CategoriaCreada, CategoriaEliminada, CategoriaRenombrada, CuentaCreada,
    GastoDeGrupoAplicado, MonedaBaseCambiada, MovimientoCorregido, MovimientoRegistrado,
    PresupuestoDefinido, PresupuestoQuitado, TasaEliminada, TasaRegistrada,
};

use crate::sqlite_eventos::{
    AlmacenEventosSqlite, ErrorAlmacen, EventoAlmacenado, PendienteAlmacenada,
};

/// Convierte un evento tipado de `aplicacion` a la fila genérica que
/// entiende `sqlite_eventos`. Lo usan tanto `guardar` como
/// `aplicar_lote_de_cambios`.
fn evento_libro_a_fila(evento: EventoLibro) -> Result<EventoAlmacenado, ErrorAlmacen> {
    let tipo = evento.datos.tipo().to_string();
    let cuenta_id = evento.datos.cuenta_id().map(str::to_string);
    let origen_id = evento.datos.origen_id().map(str::to_string);

    // SQLite guarda los datos específicos del evento como JSON, sin
    // agregar la envoltura del enum DatosEvento.
    let datos = match &evento.datos {
        DatosEvento::CuentaCreada(datos) => serde_json::to_string(datos),

        DatosEvento::CategoriaCreada(datos) => serde_json::to_string(datos),

        DatosEvento::CategoriaRenombrada(datos) => serde_json::to_string(datos),

        DatosEvento::CategoriaArchivada(datos) => serde_json::to_string(datos),

        DatosEvento::CategoriaEliminada(datos) => serde_json::to_string(datos),

        DatosEvento::PresupuestoDefinido(datos) => serde_json::to_string(datos),

        DatosEvento::PresupuestoQuitado(datos) => serde_json::to_string(datos),

        DatosEvento::MovimientoRegistrado(datos) => serde_json::to_string(datos),

        DatosEvento::MovimientoCorregido(datos) => serde_json::to_string(datos),

        DatosEvento::TasaRegistrada(datos) => serde_json::to_string(datos),

        DatosEvento::TasaEliminada(datos) => serde_json::to_string(datos),

        DatosEvento::MonedaBaseCambiada(datos) => serde_json::to_string(datos),

        DatosEvento::MonedaCreada(datos) => serde_json::to_string(datos),

        DatosEvento::GastoDeGrupoAplicado(datos) => serde_json::to_string(datos),
    }
    .map_err(ErrorAlmacen::FormatoEvento)?;

    Ok(EventoAlmacenado {
        id: evento.id,
        tipo,
        registrado_en: evento.momento,
        dispositivo: evento.dispositivo_origen,
        datos,
        cuenta_id,
        origen_id,
    })
}

impl AlmacenEventos for AlmacenEventosSqlite {
    type Error = ErrorAlmacen;

    fn guardar(&mut self, evento: EventoLibro) -> Result<(), Self::Error> {
        let fila = evento_libro_a_fila(evento)?;
        self.insertar(&fila)?;

        Ok(())
    }

    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error> {
        // Se leen todos los eventos almacenados en SQLite.
        // Después se reconstruye la variante de dominio correspondiente.
        AlmacenEventosSqlite::listar(self)?
            .into_iter()
            .filter_map(|evento| {
                let datos =
                    match evento.tipo.as_str() {
                        CuentaCreada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::CuentaCreada)
                        }

                        CategoriaCreada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::CategoriaCreada)
                        }

                        CategoriaRenombrada::TIPO => serde_json::from_str(&evento.datos)
                            .map(DatosEvento::CategoriaRenombrada),

                        CategoriaArchivada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::CategoriaArchivada)
                        }

                        CategoriaEliminada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::CategoriaEliminada)
                        }

                        PresupuestoDefinido::TIPO => serde_json::from_str(&evento.datos)
                            .map(DatosEvento::PresupuestoDefinido),

                        PresupuestoQuitado::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::PresupuestoQuitado)
                        }

                        MovimientoRegistrado::TIPO => serde_json::from_str(&evento.datos)
                            .map(DatosEvento::MovimientoRegistrado),

                        MovimientoCorregido::TIPO => serde_json::from_str(&evento.datos)
                            .map(DatosEvento::MovimientoCorregido),

                        TasaRegistrada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::TasaRegistrada)
                        }

                        TasaEliminada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::TasaEliminada)
                        }

                        MonedaBaseCambiada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::MonedaBaseCambiada)
                        }

                        MonedaCreada::TIPO => {
                            serde_json::from_str(&evento.datos).map(DatosEvento::MonedaCreada)
                        }

                        GastoDeGrupoAplicado::TIPO => serde_json::from_str(&evento.datos)
                            .map(DatosEvento::GastoDeGrupoAplicado),

                        // Si en SQLite existe un evento perteneciente a otra
                        // versión del sistema, esta aplicación simplemente lo ignora.
                        _ => return None,
                    };

                Some(datos.map(|datos| EventoLibro {
                    id: evento.id,
                    momento: evento.registrado_en,
                    dispositivo_origen: evento.dispositivo,
                    datos,
                }))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::FormatoEvento)
    }

    fn aplicar_lote_de_cambios(&mut self, lote: LoteDeCambios) -> Result<(), Self::Error> {
        let eventos = lote
            .eventos_nuevos
            .into_iter()
            .map(evento_libro_a_fila)
            .collect::<Result<Vec<_>, _>>()?;

        let pendientes_nuevos: Vec<PendienteAlmacenada> = lote
            .pendientes_nuevos
            .into_iter()
            .map(|pendiente| PendienteAlmacenada {
                origen_id: pendiente.origen_id,
                grupo_id: pendiente.grupo_id,
                datos: pendiente.datos,
                llegada: pendiente.llegada,
            })
            .collect();

        AlmacenEventosSqlite::aplicar_lote(
            self,
            &eventos,
            &pendientes_nuevos,
            &lote.ids_pendientes_resueltos,
            &lote.cuentas_por_grupo_actualizadas,
            lote.nuevo_cursor,
            lote.sincronizado_en.as_deref(),
        )
    }

    fn cursor_sincronizacion(&self) -> Result<i64, Self::Error> {
        AlmacenEventosSqlite::cursor(self)
    }

    fn listar_pendientes(&self) -> Result<Vec<PendienteDeAplicar>, Self::Error> {
        let pendientes = AlmacenEventosSqlite::listar_pendientes(self)?
            .into_iter()
            .map(|pendiente| PendienteDeAplicar {
                origen_id: pendiente.origen_id,
                grupo_id: pendiente.grupo_id,
                datos: pendiente.datos,
                llegada: pendiente.llegada,
            })
            .collect();

        Ok(pendientes)
    }

    fn cuenta_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, Self::Error> {
        AlmacenEventosSqlite::cuenta_de_grupo(self, grupo_id)
    }

    fn importar_eventos(
        &mut self,
        eventos: Vec<EventoLibro>,
    ) -> Result<InformeImportacion, Self::Error> {
        let filas = eventos
            .into_iter()
            .map(evento_libro_a_fila)
            .collect::<Result<Vec<_>, _>>()?;

        AlmacenEventosSqlite::importar(self, &filas)
    }

    fn categoria_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, Self::Error> {
        AlmacenEventosSqlite::categoria_de_grupo(self, grupo_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use dominio::libro::TipoCuenta;

    fn evento_de_prueba(id: &str, cuenta_id: &str) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-01-01T00:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-prueba".to_string(),

            datos: DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: cuenta_id.to_string(),
                nombre: "Efectivo".to_string(),
                tipo: TipoCuenta::Efectivo,
                moneda: "USD".to_string(),
                saldo_inicial: "100.00".to_string(),
            }),
        }
    }

    #[test]
    fn guardar_y_listar_devuelve_el_mismo_evento() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = evento_de_prueba("e-1", "c-1");

        AlmacenEventos::guardar(&mut almacen, evento.clone()).expect("no se pudo guardar");

        let eventos = AlmacenEventos::listar(&almacen).expect("no se pudo listar");
        assert_eq!(eventos, vec![evento]);
    }

    #[test]
    fn guarda_y_lista_un_gasto_de_grupo_con_su_id_de_origen() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = EventoLibro {
            id: "evento-local".to_string(),
            momento: "2026-11-21T12:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-prueba".to_string(),
            datos: DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                origen_id: "cambio-servidor-1".to_string(),
                cuenta_id: "cuenta-1".to_string(),
                grupo_id: "grupo-1".to_string(),
                categoria_id: "cat-otros-gastos".to_string(),
                grupo_nombre: "Viaje".to_string(),
                gasto_id: "gasto-1".to_string(),
                concepto: "Cena".to_string(),
                monto: "33.33".to_string(),
                fecha: "2026-11-21".to_string(),
                con_residuo: false,
            }),
        };

        AlmacenEventos::guardar(&mut almacen, evento.clone()).expect("no se pudo guardar");

        assert_eq!(
            AlmacenEventos::listar(&almacen).expect("no se pudo listar"),
            vec![evento]
        );
        assert_eq!(
            almacen
                .listar()
                .expect("no se pudo leer el evento")
                .first()
                .and_then(|evento| evento.origen_id.as_deref()),
            Some("cambio-servidor-1")
        );
    }

    #[test]
    fn guardar_el_mismo_id_dos_veces_es_idempotente() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = evento_de_prueba("e-1", "c-1");

        AlmacenEventos::guardar(&mut almacen, evento.clone()).expect("primera vez falló");
        AlmacenEventos::guardar(&mut almacen, evento).expect("segunda vez falló");

        assert_eq!(
            AlmacenEventos::listar(&almacen)
                .expect("no se pudo listar")
                .len(),
            1
        );
    }

    #[test]
    fn listar_respeta_el_orden_de_guardado() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        AlmacenEventos::guardar(&mut almacen, evento_de_prueba("e-1", "c-1"))
            .expect("no se pudo guardar el primero");
        AlmacenEventos::guardar(&mut almacen, evento_de_prueba("e-2", "c-2"))
            .expect("no se pudo guardar el segundo");

        let ids: Vec<String> = AlmacenEventos::listar(&almacen)
            .expect("no se pudo listar")
            .into_iter()
            .map(|evento| evento.id)
            .collect();

        assert_eq!(ids, vec!["e-1", "e-2"]);
    }

    #[test]
    fn guardar_deja_el_cuenta_id_consultable_por_listar_por_cuenta() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        AlmacenEventos::guardar(&mut almacen, evento_de_prueba("e-1", "c-1"))
            .expect("no se pudo guardar");
        AlmacenEventos::guardar(&mut almacen, evento_de_prueba("e-2", "c-2"))
            .expect("no se pudo guardar");

        let de_c1 = almacen
            .listar_por_cuenta("c-1")
            .expect("no se pudo listar por cuenta");

        assert_eq!(de_c1.len(), 1);
        assert_eq!(de_c1[0].id, "e-1");
        assert_eq!(de_c1[0].cuenta_id.as_deref(), Some("c-1"));
    }

    #[test]
    fn listar_no_incluye_eventos_de_otro_tipo() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        AlmacenEventos::guardar(&mut almacen, evento_de_prueba("e-1", "c-1"))
            .expect("no se pudo guardar");

        // Un evento genérico de otro tipo no debe aparecer al listar vía el puerto.
        almacen
            .insertar(&EventoAlmacenado {
                id: "e-2".to_string(),
                tipo: "OtroEvento".to_string(),
                registrado_en: "2026-01-01T00:00:00Z".to_string(),
                dispositivo: "dispositivo-prueba".to_string(),
                datos: "{}".to_string(),
                cuenta_id: None,
                origen_id: None,
            })
            .expect("no se pudo insertar");

        let eventos = AlmacenEventos::listar(&almacen).expect("no se pudo listar");
        assert_eq!(eventos.len(), 1);
    }

    #[test]
    fn guarda_y_recupera_categoria_renombrada() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().unwrap();

        let evento = EventoLibro {
            id: "evento-1".to_string(),
            momento: "2026-12-03T10:00:00Z".to_string(),
            dispositivo_origen: "laptop".to_string(),
            datos: DatosEvento::CategoriaRenombrada(CategoriaRenombrada {
                categoria_id: "cat-1".to_string(),
                nombre: "Alimentación".to_string(),
            }),
        };

        AlmacenEventos::guardar(&mut almacen, evento.clone()).unwrap();

        let recuperados = AlmacenEventos::listar(&almacen).unwrap();

        assert_eq!(recuperados, vec![evento]);
    }

    #[test]
    fn guarda_y_recupera_eventos_de_presupuesto() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().unwrap();

        let eventos = vec![
            EventoLibro {
                id: "evento-presupuesto-1".to_string(),
                momento: "2026-11-01T10:00:00Z".to_string(),
                dispositivo_origen: "laptop".to_string(),
                datos: DatosEvento::PresupuestoDefinido(PresupuestoDefinido {
                    categoria_id: "cat-alimentacion".to_string(),
                    limite: "60000.00".to_string(),
                    moneda: "VES".to_string(),
                    umbral: "0.8".to_string(),
                    desde_mes: "2026-11".to_string(),
                }),
            },
            EventoLibro {
                id: "evento-presupuesto-2".to_string(),
                momento: "2026-12-01T10:00:00Z".to_string(),
                dispositivo_origen: "laptop".to_string(),
                datos: DatosEvento::PresupuestoQuitado(PresupuestoQuitado {
                    categoria_id: "cat-alimentacion".to_string(),
                    desde_mes: Some("2026-12".to_string()),
                }),
            },
        ];

        for evento in &eventos {
            AlmacenEventos::guardar(&mut almacen, evento.clone()).unwrap();
        }

        let recuperados = AlmacenEventos::listar(&almacen).unwrap();

        assert_eq!(recuperados, eventos);
    }
}
