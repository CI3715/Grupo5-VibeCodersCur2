use std::{collections::HashMap, collections::HashSet, convert::Infallible};

use crate::puertos::{
    AlmacenEventos, AlmacenSincronizacionLibro, DestinoLibro, EventoLibro, EventoRechazado,
    InformeImportacion, LoteDeCambios, PendienteDeAplicar,
};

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
    // Entrega 8: sincronización del libro.
    lotes_leidos: HashSet<String>,
    eventos_enviados: HashSet<String>,
    destino_libro: Option<DestinoLibro>,
    ultima_sincronizacion_libro: Option<String>,
    categorias_por_grupo: HashMap<String, String>,
}

/// Crea un almacén de eventos vacío.
impl AlmacenEventosMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn asignar_categoria_a_grupo(&mut self, grupo_id: &str, categoria_id: Option<&str>) {
        match categoria_id {
            Some(id) => {
                self.categorias_por_grupo
                    .insert(grupo_id.to_string(), id.to_string());
            }
            None => {
                self.categorias_por_grupo.remove(grupo_id);
            }
        }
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

    /// Devuelve una copia de los eventos almacenados, en el orden
    /// determinista (momento, dispositivo, id) — igual que la
    /// implementación de SQLite, sin importar el orden en que se guardaron
    /// aquí.
    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error> {
        let mut eventos = self.eventos.clone();
        eventos.sort_by(|a, b| {
            (&a.momento, &a.dispositivo_origen, &a.id).cmp(&(
                &b.momento,
                &b.dispositivo_origen,
                &b.id,
            ))
        });
        Ok(eventos)
    }

    /// Importa eventos de otro dispositivo: ver
    /// `AlmacenEventos::importar_eventos`. El mismo id con el mismo
    /// contenido (comparando `EventoLibro` completo, que ya incluye tipo,
    /// momento, dispositivo y datos tipados) se reconoce sin duplicar; con
    /// otro contenido se rechaza sin afectar al resto del lote.
    fn importar_eventos(
        &mut self,
        eventos: Vec<EventoLibro>,
    ) -> Result<InformeImportacion, Self::Error> {
        let mut informe = InformeImportacion::default();

        for evento in eventos {
            match self
                .eventos
                .iter()
                .find(|existente| existente.id == evento.id)
            {
                None => {
                    self.eventos.push(evento);
                    informe.nuevos += 1;
                }
                Some(existente) if *existente == evento => {
                    informe.existentes += 1;
                }
                Some(_) => informe.rechazados.push(EventoRechazado {
                    id: evento.id,
                    motivo: "ya existe un evento con este id y otro contenido".to_string(),
                }),
            }
        }

        Ok(informe)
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

    fn categoria_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, Self::Error> {
        Ok(self.categorias_por_grupo.get(grupo_id).cloned())
    }
}

impl AlmacenSincronizacionLibro for AlmacenEventosMemoria {
    type Error = Infallible;

    fn lotes_ya_leidos(&self) -> Result<Vec<String>, Self::Error> {
        let mut lotes = self.lotes_leidos.iter().cloned().collect::<Vec<_>>();
        lotes.sort();
        Ok(lotes)
    }

    fn lote_ya_leido(&self, lote_id: &str) -> Result<bool, Self::Error> {
        Ok(self.lotes_leidos.contains(lote_id))
    }

    fn marcar_lote_leido(&mut self, lote_id: &str, _leido_en: &str) -> Result<(), Self::Error> {
        self.lotes_leidos.insert(lote_id.to_string());
        Ok(())
    }

    fn eventos_ya_enviados(&self) -> Result<Vec<String>, Self::Error> {
        Ok(self.eventos_enviados.iter().cloned().collect())
    }

    fn marcar_eventos_enviados(
        &mut self,
        ids: &[String],
        _enviado_en: &str,
    ) -> Result<(), Self::Error> {
        self.eventos_enviados.extend(ids.iter().cloned());
        Ok(())
    }

    fn destino(&self) -> Result<Option<DestinoLibro>, Self::Error> {
        Ok(self.destino_libro.clone())
    }

    fn configurar_destino(&mut self, destino: DestinoLibro) -> Result<(), Self::Error> {
        self.destino_libro = Some(destino);
        Ok(())
    }

    fn ultima_sincronizacion(&self) -> Result<Option<String>, Self::Error> {
        Ok(self.ultima_sincronizacion_libro.clone())
    }

    fn marcar_sincronizado(&mut self, momento: &str) -> Result<(), Self::Error> {
        self.ultima_sincronizacion_libro = Some(momento.to_string());
        Ok(())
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
