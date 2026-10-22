/// Puerto que proporciona el momento actual.
///
/// Permite que los casos de uso obtengan la fecha y hora
/// sin depender directamente del reloj del sistema.
pub trait Reloj {
    fn ahora(&self) -> String;

    /// Fecha local de hoy, "AAAA-MM-DD".
    fn hoy(&self) -> String;
}
