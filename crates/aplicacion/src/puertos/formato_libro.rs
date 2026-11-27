use thiserror::Error;

use super::EventoLibro;

/// Errores al convertir eventos del libro desde/hacia su formato intercambiable.
///
/// El caso de uso de sincronización no conoce JSONL ni detalles de Serde.
/// Solo necesita convertir eventos completos a bytes claros y viceversa.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorFormatoLibro {
    #[error("La versión del formato del libro no está soportada.")]
    VersionNoSoportada,

    #[error("El contenido del libro no tiene un formato válido.")]
    ArchivoInvalido,

    #[error("Ocurrió un error interno al preparar el formato del libro.")]
    Interno,
}

/// Puerto para representar eventos del libro en el mismo formato utilizado
/// por exportación/importación.
///
/// El contenido producido aquí todavía está en claro. El cifrado ocurre
/// después, mediante `CifradorLibro`.
pub trait FormatoLibro {
    /// Serializa únicamente los eventos recibidos.
    ///
    /// `exportado_en` se utiliza para el encabezado del formato.
    fn serializar(
        &self,
        eventos: &[EventoLibro],
        exportado_en: &str,
    ) -> Result<Vec<u8>, ErrorFormatoLibro>;

    /// Valida el contenido completo antes de devolver eventos.
    ///
    /// Si el archivo/lote está mal formado, no debe devolver eventos
    /// parcialmente interpretados.
    fn deserializar(&self, contenido: &[u8]) -> Result<Vec<EventoLibro>, ErrorFormatoLibro>;
}
