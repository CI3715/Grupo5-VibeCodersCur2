use dominio::libro::{Categoria, IdCategoria, TipoMovimiento};

/// Devuelve las categorías incluidas de fábrica por la aplicación.
///
/// Los identificadores son estables para que puedan utilizarse
/// desde la interfaz y desde los casos de uso.
pub(crate) fn categorias_de_fabrica() -> Vec<Categoria> {
    [
        ("cat-alimentacion", "Alimentación", TipoMovimiento::Gasto),
        ("cat-transporte", "Transporte", TipoMovimiento::Gasto),
        ("cat-servicios", "Servicios", TipoMovimiento::Gasto),
        ("cat-salud", "Salud", TipoMovimiento::Gasto),
        ("cat-educacion", "Educación", TipoMovimiento::Gasto),
        (
            "cat-entretenimiento",
            "Entretenimiento",
            TipoMovimiento::Gasto,
        ),
        ("cat-otros-gastos", "Otros gastos", TipoMovimiento::Gasto),
        ("cat-salario", "Salario", TipoMovimiento::Ingreso),
        ("cat-ventas", "Ventas", TipoMovimiento::Ingreso),
        ("cat-regalos", "Regalos", TipoMovimiento::Ingreso),
        (
            "cat-otros-ingresos",
            "Otros ingresos",
            TipoMovimiento::Ingreso,
        ),
    ]
    .into_iter()
    .map(|(id, nombre, tipo)| Categoria::nueva(IdCategoria::nuevo(id), nombre, tipo))
    .collect()
}

/// Convierte el código recibido desde la capa exterior
/// al tipo utilizado por el dominio.
pub(crate) fn tipo_desde_codigo(codigo: &str) -> Option<TipoMovimiento> {
    match codigo.trim().to_lowercase().as_str() {
        "ingreso" => Some(TipoMovimiento::Ingreso),
        "gasto" => Some(TipoMovimiento::Gasto),
        _ => None,
    }
}

/// Devuelve la representación textual estable de un tipo.
pub(crate) fn codigo_tipo(tipo: TipoMovimiento) -> &'static str {
    match tipo {
        TipoMovimiento::Ingreso => "ingreso",
        TipoMovimiento::Gasto => "gasto",
    }
}
