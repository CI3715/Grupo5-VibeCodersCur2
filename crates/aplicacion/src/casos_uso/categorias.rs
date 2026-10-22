use dominio::libro::{Categoria, IdCategoria, TipoMovimiento};

use crate::puertos::{DatosEvento, EventoLibro};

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

/// Categorías disponibles: las de fábrica más las creadas por el usuario
/// (eventos CategoriaCreada). Si una de fábrica también quedó guardada
/// como evento (por ejemplo, al cargarlas en la base), aparece una sola vez.
pub(crate) fn categorias_disponibles(eventos: &[EventoLibro]) -> Vec<Categoria> {
    let mut categorias = categorias_de_fabrica();

    for evento in eventos {
        if let DatosEvento::CategoriaCreada(datos) = &evento.datos {
            let categoria = Categoria::desde_evento(datos);
            if !categorias.iter().any(|c| c.id() == categoria.id()) {
                categorias.push(categoria);
            }
        }
    }

    categorias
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

    fn evento_categoria(id: &str, nombre: &str, tipo: TipoMovimiento) -> EventoLibro {
        let categoria = Categoria::nueva(IdCategoria::nuevo(id), nombre, tipo);
        EventoLibro {
            id: format!("evento-{id}"),
            momento: "2026-10-22T12:00:00Z".to_string(),
            dispositivo_origen: "test".to_string(),
            datos: DatosEvento::CategoriaCreada(categoria.evento_creacion()),
        }
    }

    #[test]
    fn incluye_las_de_fabrica_y_las_creadas() {
        let eventos = vec![evento_categoria("cat-1", "Mascotas", TipoMovimiento::Gasto)];

        let disponibles = categorias_disponibles(&eventos);

        assert_eq!(disponibles.len(), categorias_de_fabrica().len() + 1);
        assert!(disponibles.iter().any(|c| c.id().valor() == "cat-1"));
    }

    #[test]
    fn no_repite_las_de_fabrica_guardadas_como_eventos() {
        // Lo que deja `cargar_categorias_de_fabrica` de infraestructura.
        let eventos: Vec<EventoLibro> = categorias_de_fabrica()
            .iter()
            .map(|c| evento_categoria(c.id().valor(), c.nombre(), c.tipo()))
            .collect();

        assert_eq!(
            categorias_disponibles(&eventos).len(),
            categorias_de_fabrica().len()
        );
    }
}
