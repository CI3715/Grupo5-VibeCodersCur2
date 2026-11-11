use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::puertos::{AlmacenSesion, SesionGuardada};

/// Error simulado del almacén de secretos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorAlmacenSesionFalso;

/// Almacén de sesión en memoria para pruebas. Puede simular que el almacén
/// de secretos del sistema no está disponible.
#[derive(Default)]
pub struct AlmacenSesionMemoria {
    sesion: Mutex<Option<SesionGuardada>>,
    no_disponible: AtomicBool,
}

impl AlmacenSesionMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn con_sesion(sesion: SesionGuardada) -> Self {
        Self {
            sesion: Mutex::new(Some(sesion)),
            no_disponible: AtomicBool::new(false),
        }
    }

    /// Simula un sistema sin servicio de secretos (por ejemplo, WSL sin gnome-keyring).
    pub fn deshabilitar(&self) {
        self.no_disponible.store(true, Ordering::SeqCst);
    }

    fn revisar(&self) -> Result<(), ErrorAlmacenSesionFalso> {
        if self.no_disponible.load(Ordering::SeqCst) {
            Err(ErrorAlmacenSesionFalso)
        } else {
            Ok(())
        }
    }
}

impl AlmacenSesion for AlmacenSesionMemoria {
    type Error = ErrorAlmacenSesionFalso;

    fn guardar(&self, sesion: &SesionGuardada) -> Result<(), Self::Error> {
        self.revisar()?;
        *self.sesion.lock().unwrap() = Some(sesion.clone());
        Ok(())
    }

    fn leer(&self) -> Result<Option<SesionGuardada>, Self::Error> {
        self.revisar()?;
        Ok(self.sesion.lock().unwrap().clone())
    }

    fn borrar(&self) -> Result<(), Self::Error> {
        self.revisar()?;
        *self.sesion.lock().unwrap() = None;
        Ok(())
    }
}
