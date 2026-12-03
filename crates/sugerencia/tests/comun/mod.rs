// Categorias y gastos compartidos por las pruebas de la sugerencia
use sugerencia::{CategoriaActiva, GastoHistorial};

/// Las de gasto de fabrica con las subcategorias de la demo (seccion 2.6).
pub fn categorias() -> Vec<CategoriaActiva> {
    vec![
        categoria("cat-alimentacion", "Alimentación", None),
        categoria("sub-mercado", "Mercado", Some("cat-alimentacion")),
        categoria("sub-restaurantes", "Restaurantes", Some("cat-alimentacion")),
        categoria("sub-delivery", "Delivery", Some("cat-alimentacion")),
        categoria("cat-transporte", "Transporte", None),
        categoria("sub-gasolina", "Gasolina", Some("cat-transporte")),
        categoria("sub-taxi", "Taxi", Some("cat-transporte")),
        categoria("cat-servicios", "Servicios", None),
        categoria("cat-salud", "Salud", None),
        categoria("cat-educacion", "Educación", None),
        categoria("cat-entretenimiento", "Entretenimiento", None),
        categoria("cat-otros-gastos", "Otros gastos", None),
    ]
}

pub fn categoria(id: &str, nombre: &str, padre_id: Option<&str>) -> CategoriaActiva {
    CategoriaActiva {
        id: id.to_string(),
        nombre: nombre.to_string(),
        padre_id: padre_id.map(str::to_string),
    }
}

pub fn gasto(nota: &str, categoria_id: &str) -> GastoHistorial {
    GastoHistorial {
        nota: nota.to_string(),
        categoria_id: categoria_id.to_string(),
    }
}
