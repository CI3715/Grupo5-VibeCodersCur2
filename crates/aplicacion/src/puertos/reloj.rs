pub trait Reloj {
    fn ahora(&self) -> String;

    /// Fecha local de hoy, "AAAA-MM-DD".
    fn hoy(&self) -> String;
}
