use std::cell::RefCell;
use std::rc::Rc;

use crate::puertos::{ErrorTransporteSincronizacion, LoteSincronizacion, TransporteSincronizacion};

/// Estado compartido que simula un destino de sincronización.
///
/// En producción este destino será una carpeta compartida o un repositorio
/// Git. Para las pruebas usamos memoria, pero varios dispositivos deben
/// poder apuntar al mismo destino.
#[derive(Debug)]
struct EstadoDestinoMemoria {
    lotes: Vec<LoteSincronizacion>,
    accesible: bool,
}

/// Destino compartido para los transportes de prueba.
///
/// Se puede clonar porque todas las copias apuntan al mismo estado mediante
/// `Rc<RefCell<_>>`.
///
/// Ejemplo:
///
/// ```text
/// destino
///   ├── transporte laptop
///   └── transporte teléfono
/// ```
#[derive(Debug, Clone)]
pub struct DestinoSincronizacionMemoria {
    estado: Rc<RefCell<EstadoDestinoMemoria>>,
}

impl DestinoSincronizacionMemoria {
    /// Crea un destino vacío y accesible.
    pub fn nuevo() -> Self {
        Self {
            estado: Rc::new(RefCell::new(EstadoDestinoMemoria {
                lotes: Vec::new(),
                accesible: true,
            })),
        }
    }

    /// Permite simular que el destino deja de estar disponible.
    ///
    /// Esto servirá para comprobar que una sincronización fallida no
    /// provoca pérdida de eventos ni marca datos como enviados.
    pub fn establecer_accesible(&self, accesible: bool) {
        self.estado.borrow_mut().accesible = accesible;
    }

    /// Cantidad de lotes almacenados.
    ///
    /// Es útil en pruebas para verificar que reenviar exactamente el mismo
    /// lote no lo duplica.
    pub fn cantidad_lotes(&self) -> usize {
        self.estado.borrow().lotes.len()
    }
}

impl Default for DestinoSincronizacionMemoria {
    fn default() -> Self {
        Self::nuevo()
    }
}

/// Implementación en memoria de [`TransporteSincronizacion`].
///
/// Cada instancia representa un dispositivo concreto. Varias instancias
/// pueden compartir el mismo [`DestinoSincronizacionMemoria`].
#[derive(Debug)]
pub struct TransporteSincronizacionMemoria {
    dispositivo_actual: String,
    destino: DestinoSincronizacionMemoria,
}

impl TransporteSincronizacionMemoria {
    pub fn nuevo(
        dispositivo_actual: impl Into<String>,
        destino: DestinoSincronizacionMemoria,
    ) -> Self {
        Self {
            dispositivo_actual: dispositivo_actual.into(),
            destino,
        }
    }
}

impl TransporteSincronizacion for TransporteSincronizacionMemoria {
    fn traer(
        &mut self,
        lotes_ya_leidos: &[String],
    ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteSincronizacion> {
        let estado = self.destino.estado.borrow();

        if !estado.accesible {
            return Err(ErrorTransporteSincronizacion::DestinoInaccesible);
        }

        let mut lotes = estado
            .lotes
            .iter()
            .filter(|lote| lote.dispositivo_origen != self.dispositivo_actual)
            .filter(|lote| !lotes_ya_leidos.contains(&lote.id))
            .cloned()
            .collect::<Vec<_>>();

        // El contrato no depende del orden del sistema de archivos ni del
        // repositorio. El fake devuelve un orden estable para que las pruebas
        // sean reproducibles.
        lotes.sort_by(|a, b| a.id.cmp(&b.id));

        Ok(lotes)
    }

    fn enviar(&mut self, lote: &LoteSincronizacion) -> Result<(), ErrorTransporteSincronizacion> {
        let mut estado = self.destino.estado.borrow_mut();

        if !estado.accesible {
            return Err(ErrorTransporteSincronizacion::DestinoInaccesible);
        }

        // Cada dispositivo únicamente puede escribir sus propios lotes.
        if lote.dispositivo_origen != self.dispositivo_actual {
            return Err(ErrorTransporteSincronizacion::Interno);
        }

        // Los lotes son inmutables.
        //
        // Si el mismo lote ya había sido escrito, repetir el envío es
        // idempotente. Esto permite reintentar una sincronización sin crear
        // duplicados.
        if let Some(existente) = estado
            .lotes
            .iter()
            .find(|existente| existente.id == lote.id)
        {
            if existente == lote {
                return Ok(());
            }

            // El mismo id con contenido distinto violaría la inmutabilidad
            // del lote.
            return Err(ErrorTransporteSincronizacion::Interno);
        }

        estado.lotes.push(lote.clone());

        Ok(())
    }

    fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion> {
        let estado = self.destino.estado.borrow();

        if !estado.accesible {
            return Err(ErrorTransporteSincronizacion::DestinoInaccesible);
        }

        // El transporte en memoria, igual que el de carpeta compartida,
        // no necesita un paso adicional de publicación.
        Ok(())
    }
}
