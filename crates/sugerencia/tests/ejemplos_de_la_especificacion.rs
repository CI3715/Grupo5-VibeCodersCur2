// Tabla de la seccion 2.4 y sugerencias del flujo de la demo (seccion 2.6)

mod comun;

use comun::{categoria, categorias, gasto};
use sugerencia::IndiceSugerencias;

/// Ruta y motivo, o nada.
fn sugerida(
    indice: &IndiceSugerencias,
    texto: &str,
    categorias: &[sugerencia::CategoriaActiva],
) -> Option<(String, String)> {
    indice
        .sugerir(texto, categorias)
        .map(|sugerencia| (sugerencia.ruta, sugerencia.motivo))
}

fn esperada(ruta: &str, motivo: &str) -> Option<(String, String)> {
    Some((ruta.to_string(), motivo.to_string()))
}

#[test]
fn tabla_de_ejemplos_de_la_seccion_2_4() {
    let indice = IndiceSugerencias::construir([
        gasto("Mercado del sábado", "sub-mercado"),
        gasto("Gasolina bomba Las Mercedes", "sub-gasolina"),
        gasto("Pizza con amigos", "sub-restaurantes"),
    ]);
    let casos = [
        // Coincidencia exacta tras normalizar
        (
            "MERCADO DEL SÁBADO",
            esperada(
                "Alimentación > Mercado",
                "la usaste en 'Mercado del sábado'",
            ),
        ),
        // Palabra en comun con el historial
        (
            "mercado",
            esperada(
                "Alimentación > Mercado",
                "la usaste en 'Mercado del sábado'",
            ),
        ),
        (
            "gasolina",
            esperada(
                "Transporte > Gasolina",
                "la usaste en 'Gasolina bomba Las Mercedes'",
            ),
        ),
        // Diccionario de fabrica
        ("farmacia", esperada("Salud", "por la palabra 'farmacia'")),
        // Nada coincide
        ("regalo para ana", None),
    ];

    for (texto, esperada) in casos {
        assert_eq!(
            sugerida(&indice, texto, &categorias()),
            esperada,
            "texto: {texto}"
        );
    }
}

#[test]
fn demo_paso_3_con_datos_limpios() {
    let indice = IndiceSugerencias::construir([]);

    assert_eq!(
        sugerida(&indice, "mercado", &categorias()),
        esperada("Alimentación > Mercado", "por la palabra 'mercado'")
    );
    assert_eq!(
        sugerida(&indice, "farmacia", &categorias()),
        esperada("Salud", "por la palabra 'farmacia'")
    );
    assert_eq!(sugerida(&indice, "regalo para ana", &categorias()), None);
}

#[test]
fn demo_paso_3_la_eleccion_corregida_gana_la_proxima_vez() {
    let mut indice = IndiceSugerencias::construir([]);
    let sugerencia = indice.sugerir("Farmacia", &categorias()).unwrap();
    assert_eq!(sugerencia.categoria_id, "cat-salud");

    // El usuario la cambia antes de confirmar
    indice.agregar(gasto("Farmacia", "sub-mercado"));

    assert_eq!(
        sugerida(&indice, "farmacia", &categorias()),
        esperada("Alimentación > Mercado", "la usaste en 'Farmacia'")
    );
}

#[test]
fn una_correccion_sobre_el_historial_tambien_gana() {
    let mut indice = IndiceSugerencias::construir([gasto("Pizza", "sub-restaurantes")]);

    indice.agregar(gasto("Pizza", "sub-delivery"));

    assert_eq!(
        indice.sugerir("pizza", &categorias()).unwrap().categoria_id,
        "sub-delivery"
    );
}

#[test]
fn demo_paso_4_los_gastos_del_ejemplo_en_orden() {
    let mut indice = IndiceSugerencias::construir([]);
    let gastos = [
        (
            "Mercado del sábado",
            "Alimentación > Mercado",
            "por la palabra 'mercado'",
        ),
        (
            "Pizza con amigos",
            "Alimentación > Restaurantes",
            "por la palabra 'pizza'",
        ),
        (
            "Delivery de sushi",
            "Alimentación > Delivery",
            "por la palabra 'delivery'",
        ),
        (
            "Mercado",
            "Alimentación > Mercado",
            "la usaste en 'Mercado del sábado'",
        ),
    ];

    for (nota, ruta, motivo) in gastos {
        let sugerencia = indice.sugerir(nota, &categorias()).unwrap();
        assert_eq!(
            (sugerencia.ruta.as_str(), sugerencia.motivo.as_str()),
            (ruta, motivo),
            "nota: {nota}"
        );
        indice.agregar(gasto(nota, &sugerencia.categoria_id));
    }
}

#[test]
fn demo_paso_6_delivery_archivada_ya_no_se_sugiere() {
    let indice = IndiceSugerencias::construir([
        gasto("Delivery de sushi", "sub-delivery"),
        gasto("Delivery de sushi", "sub-delivery"),
    ]);
    let sin_delivery: Vec<_> = categorias()
        .into_iter()
        .filter(|categoria| categoria.id != "sub-delivery")
        .collect();

    assert_eq!(
        sugerida(&indice, "Delivery de sushi", &sin_delivery),
        esperada("Alimentación", "por la palabra 'delivery'")
    );
}

#[test]
fn una_categoria_renombrada_se_sugiere_con_su_nombre_nuevo() {
    let indice = IndiceSugerencias::construir([gasto("Mercado del sábado", "sub-mercado")]);
    let mut renombradas = categorias();
    renombradas.retain(|categoria| categoria.id != "sub-mercado");
    renombradas.push(categoria(
        "sub-mercado",
        "Supermercado",
        Some("cat-alimentacion"),
    ));

    assert_eq!(
        sugerida(&indice, "mercado", &renombradas),
        esperada(
            "Alimentación > Supermercado",
            "la usaste en 'Mercado del sábado'"
        )
    );
}
