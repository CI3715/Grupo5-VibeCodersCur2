use std::collections::BTreeMap;
use std::convert::Infallible;

use crate::puertos::{AlmacenSincronizacionLibro, DestinoLibro};

/// Implementación en memoria del estado local de sincronización del libro.
///
/// No almacena eventos del libro ni lotes físicos. Solamente recuerda:
/// - qué lotes remotos ya fueron procesados;
/// - qué eventos locales ya fueron publicados;
/// - el destino configurado;
/// - la última sincronización exitosa.
///
/// En producción este mismo estado queda detrás de SQLite.
#[derive(Debug, Clone, Default)]
pub struct AlmacenSincronizacionLibroMemoria {
    lotes_leidos: BTreeMap<String, String>,
    eventos_enviados: BTreeMap<String, String>,
    destino: Option<DestinoLibro>,
    ultima_sincronizacion: Option<String>,
}

impl AlmacenSincronizacionLibroMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Ayudante para pruebas.
    pub fn cantidad_lotes_leidos(&self) -> usize {
        self.lotes_leidos.len()
    }

    /// Ayudante para pruebas.
    pub fn cantidad_eventos_enviados(&self) -> usize {
        self.eventos_enviados.len()
    }
}

impl AlmacenSincronizacionLibro for AlmacenSincronizacionLibroMemoria {
    type Error = Infallible;

    fn lotes_ya_leidos(&self) -> Result<Vec<String>, Self::Error> {
        Ok(self.lotes_leidos.keys().cloned().collect())
    }

    fn lote_ya_leido(&self, lote_id: &str) -> Result<bool, Self::Error> {
        Ok(self.lotes_leidos.contains_key(lote_id))
    }

    fn marcar_lote_leido(&mut self, lote_id: &str, leido_en: &str) -> Result<(), Self::Error> {
        self.lotes_leidos
            .insert(lote_id.to_string(), leido_en.to_string());

        Ok(())
    }

    fn eventos_ya_enviados(&self) -> Result<Vec<String>, Self::Error> {
        Ok(self.eventos_enviados.keys().cloned().collect())
    }

    fn marcar_eventos_enviados(
        &mut self,
        ids: &[String],
        enviado_en: &str,
    ) -> Result<(), Self::Error> {
        for id in ids {
            self.eventos_enviados
                .insert(id.clone(), enviado_en.to_string());
        }

        Ok(())
    }

    fn destino(&self) -> Result<Option<DestinoLibro>, Self::Error> {
        Ok(self.destino.clone())
    }

    fn configurar_destino(&mut self, destino: DestinoLibro) -> Result<(), Self::Error> {
        self.destino = Some(destino);

        Ok(())
    }

    fn ultima_sincronizacion(&self) -> Result<Option<String>, Self::Error> {
        Ok(self.ultima_sincronizacion.clone())
    }

    fn marcar_sincronizado(&mut self, momento: &str) -> Result<(), Self::Error> {
        self.ultima_sincronizacion = Some(momento.to_string());

        Ok(())
    }
}
