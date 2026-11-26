use thiserror::Error;

/// Lote físico intercambiado entre dispositivos.
///
/// `TransporteSincronizacion` no conoce el contenido del libro ni cómo
/// está cifrado. Para el transporte, un lote es simplemente un conjunto
/// opaco de bytes identificado de forma única.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoteSincronizacion {
    /// Identificador único e inmutable del lote.
    ///
    /// Debe ser único entre todos los dispositivos que comparten
    /// el mismo destino.
    pub id: String,

    /// Dispositivo que creó el lote.
    ///
    /// Un transporte nunca debe devolver como lote remoto un lote
    /// creado por el propio dispositivo.
    pub dispositivo_origen: String,

    /// Contenido completo del archivo del lote.
    ///
    /// Normalmente será contenido cifrado. El transporte no debe
    /// intentar interpretarlo ni modificarlo.
    pub contenido: Vec<u8>,
}

/// Errores propios de mover/publicar lotes.
///
/// Los errores relacionados con el formato del libro o con el cifrado
/// pertenecen a otras capas y no deben aparecer aquí.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorTransporteSincronizacion {
    /// No fue posible acceder al repositorio o carpeta configurada.
    #[error("No se pudo acceder al destino de sincronización.")]
    DestinoInaccesible,

    /// El destino Git rechazó las credenciales.
    #[error("Las credenciales del destino fueron rechazadas.")]
    CredencialesRechazadas,

    /// En Git, el remoto cambió después de traer los últimos cambios
    /// y antes de publicar.
    ///
    /// `SincronizarLibro` utiliza este error para volver a traer,
    /// fusionar y reintentar la publicación.
    #[error("El destino remoto cambió durante la publicación.")]
    RemotoCambio,

    /// Error no recuperable del adaptador.
    #[error("Ocurrió un error interno en el transporte de sincronización.")]
    Interno,
}

/// Puerto para intercambiar lotes del libro entre dispositivos propios.
///
/// Las implementaciones previstas son:
/// - memoria, para pruebas;
/// - carpeta compartida;
/// - Git.
///
/// El transporte únicamente mueve bytes. No fusiona eventos, no cifra,
/// no descifra y no conoce cuentas, movimientos ni ningún otro dato
/// del libro.
///
/// Cada adaptador conoce el identificador del dispositivo actual, por
/// lo que `traer` devuelve exclusivamente lotes creados por OTROS
/// dispositivos.
pub trait TransporteSincronizacion {
    /// Obtiene los lotes disponibles en el destino que:
    ///
    /// - fueron creados por otros dispositivos;
    /// - no aparecen en `lotes_ya_leidos`.
    ///
    /// El método no debe modificar ni eliminar lotes existentes.
    fn traer(
        &mut self,
        lotes_ya_leidos: &[String],
    ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteSincronizacion>;

    /// Escribe un nuevo lote perteneciente al dispositivo actual.
    ///
    /// Los lotes son inmutables: un adaptador nunca debe modificar
    /// posteriormente un lote que ya haya sido escrito.
    ///
    /// En carpeta compartida esto implica escribir primero un archivo
    /// temporal y luego renombrarlo al nombre definitivo.
    fn enviar(&mut self, lote: &LoteSincronizacion) -> Result<(), ErrorTransporteSincronizacion>;

    /// Publica los cambios pendientes del transporte.
    ///
    /// - Memoria: no hace nada.
    /// - Carpeta compartida: no hace nada.
    /// - Git: commit + push.
    ///
    /// Si un push de Git falla porque el remoto cambió desde el último
    /// `traer`, devuelve `RemotoCambio` para que el caso de uso pueda
    /// volver a traer y reintentar.
    fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion>;
}
