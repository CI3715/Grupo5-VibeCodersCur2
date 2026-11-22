use std::{collections::HashMap, convert::Infallible};

use crate::puertos::{AlmacenEventos, EventoLibro, LoteDeCambios, PendienteDeAplicar};

/// Implementación en memoria del puerto AlmacenEventos.
///
/// Se utiliza principalmente en pruebas para ejecutar los casos
/// de uso sin depender de SQLite ni de otros recursos externos.
#[derive(Debug, Default)]
pub struct AlmacenEventosMemoria {
    eventos: Vec<EventoLibro>,
    pendientes: Vec<PendienteDeAplicar>,
    cuentas_por_grupo: HashMap<String, String>,
    cursor: i64,
}

/// Crea un almacén de eventos vacío.
impl AlmacenEventosMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

impl AlmacenEventos for AlmacenEventosMemoria {
    type Error = Infallible;

    /// Guarda el evento únicamente si no existe otro
    /// con el mismo identificador.
    fn guardar(&mut self, evento: EventoLibro) -> Result<(), Self::Error> {
        let ya_existe = self
            .eventos
            .iter()
            .any(|existente| existente.id == evento.id);

        if !ya_existe {
            self.eventos.push(evento);
        }

        Ok(())
    }

    /// Devuelve una copia de los eventos almacenados.
    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error> {
        Ok(self.eventos.clone())
    }

    /// En memoria no hay forma de que una escritura falle a medias, así
    /// que "atómico" aquí es automático: o todo el lote se aplica, o
    /// ninguna de las llamadas de este método puede fallar (`Infallible`).
    fn aplicar_lote_de_cambios(&mut self, lote: LoteDeCambios) -> Result<(), Self::Error> {
        for evento in lote.eventos_nuevos {
            self.guardar(evento)?;
        }

        for pendiente in lote.pendientes_nuevos {
            let ya_existe = self
                .pendientes
                .iter()
                .any(|existente| existente.origen_id == pendiente.origen_id);
            if !ya_existe {
                self.pendientes.push(pendiente);
            }
        }

        for cuenta in lote.cuentas_por_grupo_actualizadas {
            self.cuentas_por_grupo
                .insert(cuenta.grupo_id, cuenta.cuenta_id);
        }

        self.pendientes
            .retain(|pendiente| !lote.ids_pendientes_resueltos.contains(&pendiente.origen_id));

        self.cursor = lote.nuevo_cursor;

        Ok(())
    }

    fn cursor_sincronizacion(&self) -> Result<i64, Self::Error> {
        Ok(self.cursor)
    }

    fn listar_pendientes(&self) -> Result<Vec<PendienteDeAplicar>, Self::Error> {
        Ok(self.pendientes.clone())
    }

    fn cuenta_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, Self::Error> {
        Ok(self.cuentas_por_grupo.get(grupo_id).cloned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puertos::{AlmacenEventos, DatosEvento};
    use dominio::libro::{CuentaCreada, TipoCuenta};

    fn evento(id: &str) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-10-18T12:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-test".to_string(),
            // El almacén puede contener distintos tipos de eventos.
            // Para esta prueba construimos específicamente un CuentaCreada.
            datos: DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: "cuenta-001".to_string(),
                nombre: "Banesco".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: "USD".to_string(),
                saldo_inicial: "100.00".to_string(),
            }),
        }
    }

    #[test]
    fn guarda_y_lista_eventos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen.guardar(evento("evento-001")).unwrap();

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].id, "evento-001");
    }

    #[test]
    fn no_duplica_un_evento_con_el_mismo_id() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen.guardar(evento("evento-001")).unwrap();
        almacen.guardar(evento("evento-001")).unwrap();

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);
    }
}
