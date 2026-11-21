//! Punto de entrega entre la sincronización y el caso de uso `AplicarCambios`
//! de Jose.
//!
//! `sincronizar` no decide qué hacer con cada evento: le entrega cada lote a
//! un [`AplicadorCambios`]. Hoy `AplicarCambios` todavía no existe, así que
//! [`PuenteProvisional`] guarda cada parte nueva como pendiente, sin tocar
//! ninguna cuenta. No se pierde nada y el cursor avanza en la misma
//! transacción (`aplicar_lote_de_cambios`). Cuando el usuario elija cuenta,
//! `ElegirCuentaDeGrupo` aplicará esos pendientes.
//!
//! PROVISIONAL, para Jose: cuando `AplicarCambios` esté listo, se implementa
//! `AplicadorCambios` llamándolo (o se cambia este trait por su firma) y se
//! cambia `PuenteProvisional` por esa implementación en
//! `commands/sincronizacion.rs`. Lo que `sincronizar` espera de vuelta es
//! [`ResumenLote`].

use std::collections::HashSet;

use aplicacion::puertos::{AlmacenEventos, LoteDeCambios, PendienteDeAplicar};

use super::contrato::{LoteRemoto, TIPO_PARTE_DE_GASTO};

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
    ) -> Result<ResumenLote, L::Error>;
}

/// Ver la documentación del módulo.
pub struct PuenteProvisional;

impl AplicadorCambios for PuenteProvisional {
    fn aplicar<L: AlmacenEventos>(
        &self,
        libro: &mut L,
        lote: &LoteRemoto,
        sincronizado_en: &str,
    ) -> Result<ResumenLote, L::Error> {
        // Lo que ya está en el libro o en pendientes, por `origen_id`. El
        // índice único de SQLite también lo impediría; revisar antes sirve
        // para contar bien los ignorados.
        let mut vistos: HashSet<String> = libro
            .listar()?
            .into_iter()
            .filter_map(|e| e.datos.origen_id().map(str::to_string))
            .collect();
        vistos.extend(libro.listar_pendientes()?.into_iter().map(|p| p.origen_id));

        let mut resumen = ResumenLote::default();
        let mut pendientes_nuevos = Vec::new();

        for cambio in &lote.eventos {
            let grupo_id = cambio.grupo_id();
            let es_conocido = cambio.tipo == TIPO_PARTE_DE_GASTO && grupo_id.is_some();
            if !es_conocido || !vistos.insert(cambio.id.clone()) {
                resumen.ignorados += 1;
                continue;
            }
            pendientes_nuevos.push(PendienteDeAplicar {
                origen_id: cambio.id.clone(),
                grupo_id: grupo_id.unwrap_or_default().to_string(),
                datos: cambio.datos.to_string(),
                llegada: sincronizado_en.to_string(),
            });
            resumen.pendientes += 1;
        }

        libro.aplicar_lote_de_cambios(LoteDeCambios {
            eventos_nuevos: Vec::new(),
            pendientes_nuevos,
            ids_pendientes_resueltos: Vec::new(),
            nuevo_cursor: lote.cursor,
            sincronizado_en: sincronizado_en.to_string(),
        })?;

        Ok(resumen)
    }
}
