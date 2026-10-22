/// Puerto encargado de generar identificadores únicos.
pub trait GeneradorIds {
    fn generar(&self) -> String;
}
