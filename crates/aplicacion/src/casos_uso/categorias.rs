use dominio::libro::{Categoria, IdCategoria, TipoMovimiento};

/// Devuelve las categorías incluidas de fábrica por la aplicación.
///
/// Los identificadores son estables para que puedan utilizarse
/// desde la interfaz y desde los casos de uso. Es la única lista:
/// infraestructura la reutiliza para cargarlas en la base.
pub fn categorias_de_fabrica() -> Vec<Categoria> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn conserva_las_categorias_de_fabrica() {
        let categorias = categorias_de_fabrica();

        let ids: Vec<&str> = categorias
            .iter()
            .map(|categoria| categoria.id().valor())
            .collect();

        assert_eq!(
            ids,
            vec![
                "cat-alimentacion",
                "cat-transporte",
                "cat-servicios",
                "cat-salud",
                "cat-educacion",
                "cat-entretenimiento",
                "cat-otros-gastos",
                "cat-salario",
                "cat-ventas",
                "cat-regalos",
                "cat-otros-ingresos",
            ]
        );
    }

    #[test]
    fn las_categorias_de_fabrica_tienen_ids_unicos() {
        let categorias = categorias_de_fabrica();

        let ids: HashSet<&str> = categorias
            .iter()
            .map(|categoria| categoria.id().valor())
            .collect();

        assert_eq!(ids.len(), categorias.len());
    }

    #[test]
    fn convierte_correctamente_los_tipos_de_movimiento() {
        assert_eq!(tipo_desde_codigo(" GASTO "), Some(TipoMovimiento::Gasto));

        assert_eq!(tipo_desde_codigo("Ingreso"), Some(TipoMovimiento::Ingreso));

        assert_eq!(tipo_desde_codigo("otro"), None);

        assert_eq!(codigo_tipo(TipoMovimiento::Gasto), "gasto");
        assert_eq!(codigo_tipo(TipoMovimiento::Ingreso), "ingreso");
    }
}
