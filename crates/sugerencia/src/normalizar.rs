/// Palabras gramaticales que no cuentan; las de menos de 3 letras ya quedan fuera.
const PALABRAS_VACIAS: &[&str] = &[
    "con", "para", "por", "del", "las", "los", "una", "uno", "unos", "unas", "que", "sin", "sobre",
    "entre", "hasta", "desde", "hacia", "segun", "tras", "como", "pero", "mas", "muy", "este",
    "esta", "estos", "estas", "ese", "esa", "esos", "esas", "aquel", "aquella", "mis", "tus",
    "sus", "nos", "les", "ella", "ellos", "ellas", "nuestro", "nuestra", "otro", "otra", "otros",
    "otras",
];

const MINIMO_LETRAS: usize = 3;

/// Minusculas, sin acentos ni signos, espacios simples.
///
/// ```
/// use sugerencia::normalizar;
///
/// assert_eq!(normalizar("Mercado del Sábado!"), "mercado del sabado");
/// assert_eq!(normalizar("  pizza/pasta  "), "pizza pasta");
/// ```
pub fn normalizar(texto: &str) -> String {
    let mut normalizado = String::with_capacity(texto.len());
    let mut separar = false;

    for letra in texto.chars().flat_map(char::to_lowercase) {
        if es_acento_suelto(letra) {
            continue;
        }
        let letra = sin_acento(letra);
        if letra.is_alphanumeric() {
            if separar && !normalizado.is_empty() {
                normalizado.push(' ');
            }
            separar = false;
            normalizado.push(letra);
        } else {
            separar = true;
        }
    }

    normalizado
}

/// Palabras de 3 letras o mas que no son vacias, sin repetir y en orden de aparicion.
///
/// ```
/// use sugerencia::palabras_significativas;
///
/// assert_eq!(palabras_significativas("Regalo para Ana"), ["regalo", "ana"]);
/// ```
pub fn palabras_significativas(texto: &str) -> Vec<String> {
    palabras_de(&normalizar(texto))
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// Igual que `palabras_significativas`, con el texto ya normalizado.
pub(crate) fn palabras_de(normalizado: &str) -> Vec<&str> {
    let mut palabras: Vec<&str> = Vec::new();
    for palabra in normalizado.split(' ') {
        let significativa =
            palabra.chars().count() >= MINIMO_LETRAS && !PALABRAS_VACIAS.contains(&palabra);
        if significativa && !palabras.contains(&palabra) {
            palabras.push(palabra);
        }
    }
    palabras
}

// Marcas de acento separadas de la letra (texto en forma NFD)
fn es_acento_suelto(letra: char) -> bool {
    ('\u{0300}'..='\u{036F}').contains(&letra)
}

// La ñ se trata igual que los acentos (ADR 0004)
fn sin_acento(letra: char) -> char {
    match letra {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        'ñ' => 'n',
        otra => otra,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_ejemplo_de_la_especificacion_queda_igual() {
        assert_eq!(normalizar("Mercado del Sábado!"), "mercado del sabado");
        assert_eq!(normalizar("mercado del sabado"), "mercado del sabado");
        assert_eq!(normalizar("MERCADO DEL SÁBADO"), "mercado del sabado");
    }

    #[test]
    fn quita_acentos_dieresis_y_la_enie() {
        assert_eq!(normalizar("Pingüino"), "pinguino");
        assert_eq!(normalizar("Ñame del AÑO"), "name del ano");
        assert_eq!(normalizar("Café Crème"), "cafe creme");
    }

    #[test]
    fn quita_los_acentos_sueltos_del_texto_en_nfd() {
        assert_eq!(normalizar("Sa\u{0301}bado"), "sabado");
        assert_eq!(normalizar("An\u{0303}o"), "ano");
    }

    #[test]
    fn los_signos_separan_palabras() {
        assert_eq!(normalizar("pizza/pasta"), "pizza pasta");
        assert_eq!(normalizar("¡Delivery! (sushi), $30"), "delivery sushi 30");
        assert_eq!(normalizar("McDonald's"), "mcdonald s");
    }

    #[test]
    fn deja_espacios_simples_sin_bordes() {
        assert_eq!(normalizar("  Pizza   con\tamigos \n"), "pizza con amigos");
    }

    #[test]
    fn conserva_los_digitos() {
        assert_eq!(normalizar("Gasolina 95"), "gasolina 95");
    }

    #[test]
    fn un_texto_sin_letras_queda_vacio() {
        assert_eq!(normalizar(""), "");
        assert_eq!(normalizar("  ¡¿...?!  "), "");
    }

    #[test]
    fn palabras_de_los_ejemplos_de_la_especificacion() {
        assert_eq!(
            palabras_significativas("Mercado del sábado"),
            ["mercado", "sabado"]
        );
        assert_eq!(
            palabras_significativas("Gasolina bomba Las Mercedes"),
            ["gasolina", "bomba", "mercedes"]
        );
        assert_eq!(
            palabras_significativas("Pizza con amigos"),
            ["pizza", "amigos"]
        );
        assert_eq!(
            palabras_significativas("regalo para ana"),
            ["regalo", "ana"]
        );
    }

    #[test]
    fn descarta_las_cortas_y_las_vacias() {
        assert!(palabras_significativas("de la en y a mi").is_empty());
        assert!(palabras_significativas("para con por según más").is_empty());
    }

    #[test]
    fn no_repite_y_respeta_el_orden() {
        assert_eq!(
            palabras_significativas("Mercado mercado MERCADO farmacia"),
            ["mercado", "farmacia"]
        );
        assert_eq!(
            palabras_significativas("farmacia y mercado"),
            ["farmacia", "mercado"]
        );
    }

    #[test]
    fn la_lista_de_vacias_esta_normalizada() {
        for vacia in PALABRAS_VACIAS {
            assert_eq!(normalizar(vacia), *vacia, "{vacia} no esta normalizada");
            assert!(vacia.chars().count() >= MINIMO_LETRAS, "{vacia} es corta");
        }
    }
}
