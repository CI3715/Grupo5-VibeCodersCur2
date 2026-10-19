use dominio::libro::CuentaCreada;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventoLibro {
    pub id: String,
    pub momento: String,
    pub dispositivo_origen: String,
    pub datos: CuentaCreada,
}

pub trait AlmacenEventos {
    type Error;

    fn guardar(&mut self, evento: EventoLibro) -> Result<(), Self::Error>;

    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error>;
}
