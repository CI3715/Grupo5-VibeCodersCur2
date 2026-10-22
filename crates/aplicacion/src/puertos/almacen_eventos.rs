use dominio::libro::CuentaCreada;

/// Evento completo almacenado en el libro local.
///
/// Combina los datos específicos de CuentaCreada con los
/// metadatos necesarios para identificar cuándo y dónde
/// se produjo el evento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventoLibro {
    pub id: String,
    pub momento: String,
    pub dispositivo_origen: String,
    pub datos: CuentaCreada,
}

/// Puerto utilizado por la capa de aplicación para
/// almacenar y consultar los eventos del libro.
///
/// La aplicación depende de este contrato y no conoce
/// si los eventos se guardan en memoria, SQLite u otra
/// implementación concreta.
pub trait AlmacenEventos {
    /// Tipo de error definido por cada implementación
    /// concreta del almacén.
    type Error;

    /// Guarda un evento en el libro.
    fn guardar(&mut self, evento: EventoLibro) -> Result<(), Self::Error>;

    /// Recupera los eventos almacenados para que los casos
    /// de uso puedan reconstruir el estado actual.
    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error>;
}
