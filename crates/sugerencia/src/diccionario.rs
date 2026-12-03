use std::collections::HashMap;

use crate::normalizar::normalizar;
use crate::tipos::CategoriaActiva;

/// Palabras clave que llevan a una categoria de fabrica o a una de sus subcategorias.
struct Destino {
    /// Id de la categoria de fabrica; no cambia aunque el usuario la renombre.
    padre_id: &'static str,
    /// Nombre de la subcategoria, si el usuario la creo.
    subcategoria: Option<&'static str>,
    /// Ya normalizadas.
    palabras: &'static [&'static str],
}

const ALIMENTACION: &str = "cat-alimentacion";
const TRANSPORTE: &str = "cat-transporte";
const SERVICIOS: &str = "cat-servicios";
const SALUD: &str = "cat-salud";
const EDUCACION: &str = "cat-educacion";
const ENTRETENIMIENTO: &str = "cat-entretenimiento";

// Nunca "Otros gastos" ni categorias de ingreso (ADR 0004)
const DICCIONARIO: &[Destino] = &[
    Destino {
        padre_id: ALIMENTACION,
        subcategoria: Some("Mercado"),
        palabras: &[
            "mercado",
            "supermercado",
            "automercado",
            "abasto",
            "bodega",
            "viveres",
            "verduras",
            "frutas",
            "carniceria",
            "charcuteria",
            "pescaderia",
        ],
    },
    Destino {
        padre_id: ALIMENTACION,
        subcategoria: Some("Restaurantes"),
        palabras: &[
            "restaurante",
            "restaurant",
            "pizza",
            "pizzeria",
            "hamburguesa",
            "arepera",
            "parrilla",
            "sushi",
            "almuerzo",
            "cena",
            "desayuno",
        ],
    },
    Destino {
        padre_id: ALIMENTACION,
        subcategoria: Some("Delivery"),
        palabras: &["delivery", "pedidosya"],
    },
    Destino {
        padre_id: ALIMENTACION,
        subcategoria: None,
        palabras: &["comida", "panaderia", "cafe", "golosinas", "chucherias"],
    },
    Destino {
        padre_id: TRANSPORTE,
        subcategoria: Some("Gasolina"),
        palabras: &["gasolina", "gasoil", "combustible"],
    },
    Destino {
        padre_id: TRANSPORTE,
        subcategoria: Some("Taxi"),
        palabras: &["taxi", "mototaxi", "uber", "ridery"],
    },
    Destino {
        padre_id: TRANSPORTE,
        subcategoria: None,
        palabras: &[
            "transporte",
            "pasaje",
            "pasajes",
            "metro",
            "metrobus",
            "autobus",
            "bus",
            "buseta",
            "peaje",
            "estacionamiento",
            "mecanico",
            "cauchos",
            "repuestos",
            "autolavado",
            "vuelo",
            "aerolinea",
        ],
    },
    Destino {
        padre_id: SERVICIOS,
        subcategoria: None,
        palabras: &[
            "luz",
            "electricidad",
            "corpoelec",
            "agua",
            "hidrocapital",
            "gas",
            "internet",
            "telefono",
            "cantv",
            "movistar",
            "digitel",
            "movilnet",
            "recarga",
            "condominio",
            "alquiler",
            "aseo",
        ],
    },
    Destino {
        padre_id: SALUD,
        subcategoria: None,
        palabras: &[
            "farmacia",
            "medicina",
            "medicinas",
            "medicamento",
            "medicamentos",
            "pastillas",
            "medico",
            "doctor",
            "consulta",
            "clinica",
            "hospital",
            "odontologo",
            "dentista",
            "laboratorio",
            "optica",
            "vacuna",
            "psicologo",
            "terapia",
        ],
    },
    Destino {
        padre_id: EDUCACION,
        subcategoria: None,
        palabras: &[
            "colegio",
            "escuela",
            "liceo",
            "universidad",
            "matricula",
            "curso",
            "cursos",
            "clases",
            "libros",
            "cuadernos",
            "utiles",
            "papeleria",
            "fotocopias",
        ],
    },
    Destino {
        padre_id: ENTRETENIMIENTO,
        subcategoria: None,
        palabras: &[
            "cine",
            "teatro",
            "concierto",
            "museo",
            "netflix",
            "spotify",
            "disney",
            "juego",
            "juegos",
            "videojuegos",
            "fiesta",
            "rumba",
            "discoteca",
            "bar",
        ],
    },
];

/// Primera palabra del texto que lleva a una categoria activa.
pub(crate) fn buscar<'a>(
    palabras: &[String],
    activas: &HashMap<&str, &'a CategoriaActiva>,
) -> Option<(&'a CategoriaActiva, &'static str)> {
    palabras.iter().find_map(|palabra| {
        DICCIONARIO.iter().find_map(|destino| {
            let clave = destino.palabras.iter().find(|clave| **clave == palabra)?;
            resolver(destino, activas).map(|categoria| (categoria, *clave))
        })
    })
}

// La subcategoria si existe; si no, el padre si esta activo
fn resolver<'a>(
    destino: &Destino,
    activas: &HashMap<&str, &'a CategoriaActiva>,
) -> Option<&'a CategoriaActiva> {
    let subcategoria = destino.subcategoria.and_then(|nombre| {
        let nombre = normalizar(nombre);
        activas
            .values()
            .filter(|categoria| {
                categoria.padre_id.as_deref() == Some(destino.padre_id)
                    && normalizar(&categoria.nombre) == nombre
            })
            .min_by(|una, otra| una.id.cmp(&otra.id))
            .copied()
    });
    subcategoria.or_else(|| activas.get(destino.padre_id).copied())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::normalizar::{palabras_de, palabras_significativas};

    const DE_GASTO_DE_FABRICA: [&str; 6] = [
        ALIMENTACION,
        TRANSPORTE,
        SERVICIOS,
        SALUD,
        EDUCACION,
        ENTRETENIMIENTO,
    ];

    fn categoria(id: &str, nombre: &str, padre_id: Option<&str>) -> CategoriaActiva {
        CategoriaActiva {
            id: id.to_string(),
            nombre: nombre.to_string(),
            padre_id: padre_id.map(str::to_string),
        }
    }

    fn de_fabrica() -> Vec<CategoriaActiva> {
        vec![
            categoria(ALIMENTACION, "Alimentación", None),
            categoria(TRANSPORTE, "Transporte", None),
            categoria(SALUD, "Salud", None),
        ]
    }

    fn buscada(texto: &str, categorias: &[CategoriaActiva]) -> Option<(String, &'static str)> {
        let activas = categorias.iter().map(|c| (c.id.as_str(), c)).collect();
        buscar(&palabras_de(&normalizar(texto)), &activas)
            .map(|(categoria, palabra)| (categoria.id.clone(), palabra))
    }

    #[test]
    fn las_palabras_estan_normalizadas_y_son_significativas() {
        for palabra in DICCIONARIO.iter().flat_map(|destino| destino.palabras) {
            assert_eq!(
                palabras_significativas(palabra),
                [*palabra],
                "{palabra} nunca coincidiria"
            );
        }
    }

    #[test]
    fn ninguna_palabra_se_repite() {
        let mut vistas: Vec<&str> = Vec::new();
        for palabra in DICCIONARIO.iter().flat_map(|destino| destino.palabras) {
            assert!(!vistas.contains(palabra), "{palabra} esta dos veces");
            vistas.push(palabra);
        }
    }

    #[test]
    fn solo_lleva_a_categorias_de_gasto_de_fabrica() {
        for destino in DICCIONARIO {
            assert!(
                DE_GASTO_DE_FABRICA.contains(&destino.padre_id),
                "{} no es de gasto de fabrica",
                destino.padre_id
            );
        }
    }

    #[test]
    fn los_ids_existen_en_las_categorias_de_fabrica_de_aplicacion() {
        let carpeta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../aplicacion/src");
        let mut codigo = String::new();
        leer(&carpeta, &mut codigo);

        for id in DE_GASTO_DE_FABRICA {
            assert!(
                codigo.contains(&format!("\"{id}\"")),
                "{id} ya no esta en aplicacion: el diccionario dejo de funcionar"
            );
        }
    }

    fn leer(carpeta: &Path, codigo: &mut String) {
        for entrada in fs::read_dir(carpeta).unwrap() {
            let ruta = entrada.unwrap().path();
            if ruta.is_dir() {
                leer(&ruta, codigo);
            } else if ruta.extension().is_some_and(|ext| ext == "rs") {
                codigo.push_str(&fs::read_to_string(&ruta).unwrap());
            }
        }
    }

    #[test]
    fn sin_subcategoria_sugiere_el_padre() {
        assert_eq!(
            buscada("farmacia", &de_fabrica()),
            Some((SALUD.to_string(), "farmacia"))
        );
        assert_eq!(
            buscada("gasolina", &de_fabrica()),
            Some((TRANSPORTE.to_string(), "gasolina"))
        );
    }

    #[test]
    fn con_la_subcategoria_creada_la_sugiere() {
        let mut categorias = de_fabrica();
        categorias.push(categoria("sub-1", "gasolína", Some(TRANSPORTE)));

        assert_eq!(
            buscada("gasolina", &categorias),
            Some(("sub-1".to_string(), "gasolina"))
        );
    }

    #[test]
    fn el_mismo_nombre_bajo_otro_padre_no_cuenta() {
        let mut categorias = de_fabrica();
        categorias.push(categoria("sub-1", "Mercado", Some(TRANSPORTE)));

        assert_eq!(
            buscada("mercado", &categorias),
            Some((ALIMENTACION.to_string(), "mercado"))
        );
    }

    #[test]
    fn entre_hermanas_duplicadas_elige_el_menor_id() {
        let mut categorias = de_fabrica();
        categorias.push(categoria("sub-b", "Mercado", Some(ALIMENTACION)));
        categorias.push(categoria("sub-a", "Mercado", Some(ALIMENTACION)));
        categorias.push(categoria("sub-c", "mercado", Some(ALIMENTACION)));

        assert_eq!(
            buscada("mercado", &categorias),
            Some(("sub-a".to_string(), "mercado"))
        );
    }

    #[test]
    fn gana_la_primera_palabra_del_texto() {
        assert_eq!(
            buscada("farmacia y mercado", &de_fabrica()).unwrap().0,
            SALUD
        );
        assert_eq!(
            buscada("mercado y farmacia", &de_fabrica()).unwrap().0,
            ALIMENTACION
        );
    }

    #[test]
    fn salta_las_palabras_que_llevan_a_una_archivada() {
        let sin_salud: Vec<_> = de_fabrica()
            .into_iter()
            .filter(|categoria| categoria.id != SALUD)
            .collect();

        assert_eq!(buscada("farmacia", &sin_salud), None);
        assert_eq!(
            buscada("farmacia y mercado", &sin_salud).unwrap().0,
            ALIMENTACION
        );
    }

    #[test]
    fn sin_palabras_clave_no_hay_sugerencia() {
        assert_eq!(buscada("regalo para ana", &de_fabrica()), None);
        assert_eq!(buscada("farm", &de_fabrica()), None);
    }
}
