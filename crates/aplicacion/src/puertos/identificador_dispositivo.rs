/// Puerto encargado de obtener el identificador estable
/// del dispositivo donde se ejecuta la aplicación.
///
/// El identificador permite registrar qué dispositivo
/// originó cada evento del libro.

pub trait IdentificadorDispositivo {
    fn obtener(&self) -> String;
}
