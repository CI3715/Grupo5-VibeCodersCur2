/// Categoria de gasto que se puede sugerir: no archivada ni eliminada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaActiva {
    pub id: String,
    pub nombre: String,
    /// `None` si es de primer nivel.
    pub padre_id: Option<String>,
}

/// Gasto registrado a mano con nota; el historial va del mas viejo al mas nuevo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoHistorial {
    pub nota: String,
    pub categoria_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sugerencia {
    pub categoria_id: String,
    /// "Alimentación > Mercado", o solo el nombre si es de primer nivel.
    pub ruta: String,
    /// Por que se sugiere, para mostrarlo al usuario.
    pub motivo: String,
}
