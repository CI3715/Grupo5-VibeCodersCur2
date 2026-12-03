//! Sugerencia de categoría (Entrega 9). Conecta el crate `sugerencia` de
//! Rojas con el libro local. Nada de esto sale del dispositivo ni se escribe
//! en un log: las notas son texto de las compras.
//!
//! Decisiones (planificación, día 1):
//! - El historial solo usa gastos con nota registrados a mano en este
//!   dispositivo. Las partes de grupo y los ajustes son otros eventos, y lo
//!   que llega por sincronización o importación tiene otro dispositivo.
//! - El orden es el determinista del libro (momento, dispositivo, id), así
//!   "la usada más recientemente" es igual en todos lados.
//! - Las categorías activas se leen en cada consulta solo de los eventos de
//!   categoría: no hay caché que invalidar al sincronizar o importar.

use aplicacion::casos_uso::proyectar_categorias;
use aplicacion::puertos::{DatosEvento, EventoLibro};
use dominio::libro::{
    CategoriaArchivada, CategoriaCreada, CategoriaEliminada, CategoriaRenombrada,
    MovimientoRegistrado, TipoMovimiento,
};
use infraestructura::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen, EventoAlmacenado};
use sugerencia::{CategoriaActiva, GastoHistorial, IndiceSugerencias, Sugerencia};

/// Índice en memoria. Se arma una vez (al abrir la app o en la primera
/// consulta) y después solo crece con lo que el usuario registra.
#[derive(Default)]
pub struct EstadoSugerencias {
    indice: Option<IndiceSugerencias>,
}

impl EstadoSugerencias {
    pub fn construir(
        &mut self,
        almacen: &AlmacenEventosSqlite,
        dispositivo: &str,
    ) -> Result<(), ErrorAlmacen> {
        if self.indice.is_none() {
            self.indice = Some(IndiceSugerencias::construir(historial(
                almacen,
                dispositivo,
            )?));
        }
        Ok(())
    }

    /// Un gasto confirmado por el usuario. Si el índice no está armado no
    /// hace nada: al armarlo se lee de la base, donde ya está.
    pub fn agregar(&mut self, nota: Option<&str>, categoria_id: &str) {
        let (Some(indice), Some(nota)) = (self.indice.as_mut(), nota) else {
            return;
        };
        if !nota.trim().is_empty() {
            indice.agregar(GastoHistorial {
                nota: nota.to_string(),
                categoria_id: categoria_id.to_string(),
            });
        }
    }

    pub fn sugerir(
        &mut self,
        almacen: &AlmacenEventosSqlite,
        dispositivo: &str,
        texto: &str,
    ) -> Result<Option<Sugerencia>, ErrorAlmacen> {
        self.construir(almacen, dispositivo)?;
        let categorias = categorias_activas(almacen)?;
        Ok(self
            .indice
            .as_ref()
            .and_then(|indice| indice.sugerir(texto, &categorias)))
    }
}

fn historial(
    almacen: &AlmacenEventosSqlite,
    dispositivo: &str,
) -> Result<Vec<GastoHistorial>, ErrorAlmacen> {
    let mut filas: Vec<EventoAlmacenado> = almacen
        .historial_de_notas_de_gastos()?
        .into_iter()
        .filter(|fila| fila.dispositivo == dispositivo)
        .collect();
    filas.sort_by(|a, b| {
        (&a.registrado_en, &a.dispositivo, &a.id).cmp(&(&b.registrado_en, &b.dispositivo, &b.id))
    });

    Ok(filas
        .into_iter()
        .filter_map(|fila| serde_json::from_str::<MovimientoRegistrado>(&fila.datos).ok())
        .filter(|datos| datos.tipo == TipoMovimiento::Gasto)
        .filter_map(|datos| {
            let nota = datos.nota.filter(|nota| !nota.trim().is_empty())?;
            Some(GastoHistorial {
                nota,
                categoria_id: datos.categoria_id,
            })
        })
        .collect())
}

/// Categorías de gasto que se pueden sugerir: ni archivadas ni eliminadas.
fn categorias_activas(
    almacen: &AlmacenEventosSqlite,
) -> Result<Vec<CategoriaActiva>, ErrorAlmacen> {
    let mut eventos = Vec::new();
    for tipo in [
        CategoriaCreada::TIPO,
        CategoriaRenombrada::TIPO,
        CategoriaArchivada::TIPO,
        CategoriaEliminada::TIPO,
    ] {
        for fila in almacen.listar_por_tipo(tipo)? {
            if let Some(datos) = datos_de_categoria(&fila) {
                eventos.push(EventoLibro {
                    id: fila.id,
                    momento: fila.registrado_en,
                    dispositivo_origen: fila.dispositivo,
                    datos,
                });
            }
        }
    }

    let categorias = proyectar_categorias(&eventos);
    let archivadas: std::collections::HashSet<&str> = categorias
        .iter()
        .filter(|c| c.archivada || c.eliminada)
        .map(|c| c.id.as_str())
        .collect();

    Ok(categorias
        .iter()
        .filter(|c| c.tipo == TipoMovimiento::Gasto && !archivadas.contains(c.id.as_str()))
        // Una subcategoría de una principal archivada tampoco se sugiere.
        .filter(|c| {
            c.padre_id
                .as_deref()
                .is_none_or(|padre| !archivadas.contains(padre))
        })
        .map(|c| CategoriaActiva {
            id: c.id.clone(),
            nombre: c.nombre.clone(),
            padre_id: c.padre_id.clone(),
        })
        .collect())
}

fn datos_de_categoria(fila: &EventoAlmacenado) -> Option<DatosEvento> {
    let datos = &fila.datos;
    match fila.tipo.as_str() {
        CategoriaCreada::TIPO => serde_json::from_str(datos).map(DatosEvento::CategoriaCreada),
        CategoriaRenombrada::TIPO => {
            serde_json::from_str(datos).map(DatosEvento::CategoriaRenombrada)
        }
        CategoriaArchivada::TIPO => {
            serde_json::from_str(datos).map(DatosEvento::CategoriaArchivada)
        }
        CategoriaEliminada::TIPO => {
            serde_json::from_str(datos).map(DatosEvento::CategoriaEliminada)
        }
        _ => return None,
    }
    .ok()
}
