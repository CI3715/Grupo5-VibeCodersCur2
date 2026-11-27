//! Estado local de la sincronización del libro entre dispositivos del mismo
//! usuario, por Git o por carpeta compartida (Entrega 8).
//!
//! No confundir con `AlmacenEventos::cursor_sincronizacion` (Entrega 7):
//! ese es el cursor de `GET /cambios` del servidor para los gastos de
//! grupo. Este puerto es la sincronización completa del libro personal
//! entre los dispositivos de un mismo usuario, que no toca el servidor.
//!
//! PROVISIONAL: la forma exacta de este puerto depende de cómo Daniela
//! implemente `SincronizarLibro` (traer, fusionar, enviar, publicar) sobre
//! `TransporteSincronizacion`. Si el caso de uso necesita otra forma,
//! ajústenlo con confianza — lo único que debe conservarse es que el
//! almacenamiento real (tablas `sync_libro_*` en SQLite) quede detrás de
//! este puerto y nunca incluya credenciales ni la frase de cifrado: esas
//! viven en el almacén de secretos (keyring), fuera de aquí.

/// Tipo de destino configurado para sincronizar el libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDestinoLibro {
    Git,
    Carpeta,
}

/// Destino configurado para sincronizar el libro, sin credenciales ni
/// frase de cifrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinoLibro {
    pub tipo: TipoDestinoLibro,
    /// URL del remoto si es Git, o ruta del directorio si es carpeta.
    pub destino: String,
}

/// Puerto para el estado local de la sincronización del libro.
pub trait AlmacenSincronizacionLibro {
    type Error;

    fn lotes_ya_leidos(&self) -> Result<Vec<String>, Self::Error>;

    /// `true` si ya se aplicó un lote con este id (de otro dispositivo):
    /// evita volver a fusionarlo.
    fn lote_ya_leido(&self, lote_id: &str) -> Result<bool, Self::Error>;

    /// Marca un lote como leído.
    fn marcar_lote_leido(&mut self, lote_id: &str, leido_en: &str) -> Result<(), Self::Error>;

    /// Ids de eventos de este dispositivo que ya fueron incorporados
    /// a un lote saliente durable, para que otro intento de sincronización
    /// no vuelva a incluirlos en un lote diferente.
    fn eventos_ya_enviados(&self) -> Result<Vec<String>, Self::Error>;

    /// Marca eventos después de que el transporte haya persistido
    /// correctamente el lote que los contiene.
    ///
    /// El lote puede estar todavía pendiente de publicación remota.
    fn marcar_eventos_enviados(
        &mut self,
        ids: &[String],
        enviado_en: &str,
    ) -> Result<(), Self::Error>;

    /// Destino configurado, si ya se eligió uno.
    fn destino(&self) -> Result<Option<DestinoLibro>, Self::Error>;

    /// Guarda (o reemplaza) el destino configurado.
    fn configurar_destino(&mut self, destino: DestinoLibro) -> Result<(), Self::Error>;

    /// Fecha de la última sincronización exitosa (RFC 3339), si hubo
    /// alguna.
    fn ultima_sincronizacion(&self) -> Result<Option<String>, Self::Error>;

    /// Registra el momento de una sincronización exitosa.
    fn marcar_sincronizado(&mut self, momento: &str) -> Result<(), Self::Error>;
}
