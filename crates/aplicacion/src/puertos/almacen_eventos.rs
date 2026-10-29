use dominio::cambio::MonedaCreada;
use dominio::libro::{
    CategoriaCreada, CuentaCreada, MonedaBaseCambiada, MovimientoCorregido, MovimientoRegistrado,
    TasaEliminada, TasaRegistrada,
};

/// Datos específicos de cualquiera de los eventos que forman parte
/// del libro local de Cuentas Claras.
///
/// La capa de aplicación trabaja con un único almacén de eventos,
/// por lo que este enum permite guardar y recuperar distintos tipos
/// de eventos sin acoplar el puerto a uno solo de ellos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatosEvento {
    CuentaCreada(CuentaCreada),
    CategoriaCreada(CategoriaCreada),
    MovimientoRegistrado(MovimientoRegistrado),
    MovimientoCorregido(MovimientoCorregido),

    TasaRegistrada(TasaRegistrada),
    TasaEliminada(TasaEliminada),
    MonedaBaseCambiada(MonedaBaseCambiada),
    MonedaCreada(MonedaCreada),
}

impl DatosEvento {
    /// Devuelve el nombre estable con el que el evento se persiste
    /// en la columna `tipo` del almacén.
    pub fn tipo(&self) -> &'static str {
        match self {
            DatosEvento::CuentaCreada(_) => CuentaCreada::TIPO,
            DatosEvento::CategoriaCreada(_) => CategoriaCreada::TIPO,
            DatosEvento::MovimientoRegistrado(_) => MovimientoRegistrado::TIPO,
            DatosEvento::MovimientoCorregido(_) => MovimientoCorregido::TIPO,
            DatosEvento::TasaRegistrada(_) => TasaRegistrada::TIPO,
            DatosEvento::TasaEliminada(_) => TasaEliminada::TIPO,
            DatosEvento::MonedaBaseCambiada(_) => MonedaBaseCambiada::TIPO,
            DatosEvento::MonedaCreada(_) => MonedaCreada::TIPO,
        }
    }

    /// Devuelve la cuenta asociada al evento cuando aplica.
    ///
    /// Una CategoriaCreada no pertenece a una cuenta específica,
    /// por lo que devuelve None.
    pub fn cuenta_id(&self) -> Option<&str> {
        match self {
            DatosEvento::CuentaCreada(evento) => Some(&evento.cuenta_id),
            DatosEvento::CategoriaCreada(_) => None,
            DatosEvento::MovimientoRegistrado(evento) => Some(&evento.cuenta_id),
            DatosEvento::MovimientoCorregido(evento) => Some(&evento.cuenta_id),
            DatosEvento::TasaRegistrada(_)
            | DatosEvento::TasaEliminada(_)
            | DatosEvento::MonedaBaseCambiada(_)
            | DatosEvento::MonedaCreada(_) => None,
        }
    }
}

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
    pub datos: DatosEvento,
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
