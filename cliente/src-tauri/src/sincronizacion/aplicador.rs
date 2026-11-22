//! Adapta el contrato HTTP de sincronización al caso de uso `AplicarCambios`.

use aplicacion::{
    casos_uso::{AplicarCambios, CambioSincronizado},
    puertos::{AlmacenEventos, GeneradorIds, IdentificadorDispositivo},
};

use super::contrato::LoteRemoto;

/// Cuántos eventos del lote terminaron en cada lado.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumenLote {
    /// Convertidos en movimiento de la cuenta elegida.
    pub aplicados: u32,
    /// Guardados en "pendientes de aplicar" (su grupo no tiene cuenta).
    pub pendientes: u32,
    /// Ya aplicados antes o de un tipo desconocido.
    pub ignorados: u32,
}

impl ResumenLote {
    pub fn sumar(&mut self, otro: ResumenLote) {
        self.aplicados += otro.aplicados;
        self.pendientes += otro.pendientes;
        self.ignorados += otro.ignorados;
    }
}

pub trait AplicadorCambios {
    /// Aplica el lote completo y deja el cursor en `lote.cursor`, todo en
    /// una sola operación atómica. Si falla, el cursor no avanza y el lote
    /// se vuelve a pedir en la próxima sincronización.
    fn aplicar<L: AlmacenEventos>(
        &self,
        libro: &mut L,
        lote: &LoteRemoto,
        sincronizado_en: &str,
    ) -> Result<ResumenLote, String>
    where
        L::Error: std::fmt::Debug;
}

pub struct AplicadorLibro<'a, G, D> {
    pub generador_ids: &'a G,
    pub dispositivo: &'a D,
}

impl<G, D> AplicadorCambios for AplicadorLibro<'_, G, D>
where
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    fn aplicar<L: AlmacenEventos>(
        &self,
        libro: &mut L,
        lote: &LoteRemoto,
        sincronizado_en: &str,
    ) -> Result<ResumenLote, String>
    where
        L::Error: std::fmt::Debug,
    {
        let cambios: Vec<CambioSincronizado> = lote
            .eventos
            .iter()
            .map(|cambio| CambioSincronizado {
                id: cambio.id.clone(),
                tipo: cambio.tipo.clone(),
                datos: cambio.datos.clone(),
            })
            .collect();
        AplicarCambios::ejecutar(
            libro,
            &cambios,
            lote.cursor,
            sincronizado_en,
            self.generador_ids,
            self.dispositivo,
        )
        .map(|resumen| ResumenLote {
            aplicados: resumen.aplicados,
            pendientes: resumen.pendientes,
            ignorados: resumen.ignorados,
        })
        .map_err(|error| format!("{error:?}"))
    }
}
