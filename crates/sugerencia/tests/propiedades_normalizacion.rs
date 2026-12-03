// Propiedades de la normalizacion del texto (ADR 0004)

use proptest::prelude::*;
use sugerencia::{normalizar, palabras_significativas};

/// Texto como el de una nota en español, con signos y mayusculas.
fn nota() -> impl Strategy<Value = String> {
    "[a-zA-Z0-9áéíóúüñÁÉÍÓÚÜÑ ¡!¿?.,;:'()/$%-]{0,40}"
}

fn sin_acentos(texto: &str) -> String {
    texto
        .chars()
        .map(|letra| match letra {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            'Á' => 'A',
            'É' => 'E',
            'Í' => 'I',
            'Ó' => 'O',
            'Ú' | 'Ü' => 'U',
            'Ñ' => 'N',
            otra => otra,
        })
        .collect()
}

proptest! {
    #[test]
    fn normalizar_dos_veces_da_lo_mismo(texto in "\\PC{0,40}") {
        let una = normalizar(&texto);
        prop_assert_eq!(normalizar(&una), una);
    }

    #[test]
    fn queda_en_minusculas_sin_acentos_ni_signos(texto in nota()) {
        let normalizado = normalizar(&texto);
        prop_assert!(normalizado
            .chars()
            .all(|letra| letra.is_ascii_lowercase() || letra.is_ascii_digit() || letra == ' '));
        prop_assert!(!normalizado.starts_with(' ') && !normalizado.ends_with(' '));
        prop_assert!(!normalizado.contains("  "));
    }

    #[test]
    fn no_distingue_mayusculas_ni_acentos(texto in nota()) {
        let normalizado = normalizar(&texto);
        prop_assert_eq!(normalizar(&texto.to_uppercase()), normalizado.clone());
        prop_assert_eq!(normalizar(&sin_acentos(&texto)), normalizado);
    }

    #[test]
    fn los_signos_y_espacios_entre_palabras_no_importan(
        palabras in prop::collection::vec("[a-zñáéíóú0-9]{1,8}", 1..6),
        separador in "[ .,;!¡?¿/()-]{1,3}",
    ) {
        prop_assert_eq!(
            normalizar(&palabras.join(&separador)),
            normalizar(&palabras.join(" "))
        );
    }

    #[test]
    fn las_palabras_salen_del_texto_normalizado(texto in nota()) {
        let normalizado = normalizar(&texto);
        let todas: Vec<&str> = normalizado.split(' ').collect();
        let palabras = palabras_significativas(&texto);

        for (i, palabra) in palabras.iter().enumerate() {
            prop_assert!(palabra.chars().count() >= 3);
            prop_assert!(todas.contains(&palabra.as_str()));
            prop_assert!(!palabras[..i].contains(palabra), "repetida: {}", palabra);
        }
        prop_assert_eq!(palabras_significativas(&normalizado), palabras);
    }
}
