// Banco: con 50.000 gastos la sugerencia aparece en menos de 200 ms (seccion 2.4)

mod comun;

use std::hint::black_box;
use std::time::{Duration, Instant};

use comun::{categoria, categorias, gasto};
use sugerencia::{CategoriaActiva, GastoHistorial, IndiceSugerencias};

const GASTOS: usize = 50_000;
const META: Duration = Duration::from_millis(200);

/// Palabras reales que se repiten en miles de gastos.
const FRECUENTES: &[&str] = &[
    "Mercado",
    "sábado",
    "Pizza",
    "amigos",
    "Gasolina",
    "bomba",
    "Farmacia",
    "Delivery",
    "sushi",
    "Panadería",
    "café",
    "luz",
    "Taxi",
    "cine",
    "almuerzo",
];

/// Las de la demo mas 48 subcategorias, como un usuario con muchas.
fn muchas_categorias() -> Vec<CategoriaActiva> {
    let mut todas = categorias();
    for i in 0..48 {
        todas.push(categoria(
            &format!("sub-{i}"),
            &format!("Subcategoría {i}"),
            Some("cat-servicios"),
        ));
    }
    todas
}

/// Siempre el mismo historial: generador congruencial con semilla fija.
fn historial(ids: &[String]) -> Vec<GastoHistorial> {
    let mut semilla: u64 = 2026;
    let mut azar = |tope: usize| {
        semilla = semilla
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (semilla >> 33) as usize % tope
    };

    (0..GASTOS)
        .map(|_| {
            let palabras = 1 + azar(4);
            let nota: Vec<String> = (0..palabras)
                .map(|_| match azar(3) {
                    0 => FRECUENTES[azar(FRECUENTES.len())].to_string(),
                    _ => format!("compra{}", azar(5_000)),
                })
                .collect();
            gasto(&nota.join(" "), &ids[azar(ids.len())])
        })
        .collect()
}

#[test]
fn con_50000_gastos_cada_tecla_sugiere_en_menos_de_200_ms() {
    let categorias = muchas_categorias();
    let ids: Vec<String> = categorias.iter().map(|c| c.id.clone()).collect();
    let historial = historial(&ids);

    let inicio = Instant::now();
    let mut indice = IndiceSugerencias::construir(historial);
    let construir = inicio.elapsed();

    // Cada prefijo de la nota, como si se escribiera tecla por tecla
    let mut peor = Duration::ZERO;
    let mut consultas = 0;
    for nota in [
        "Mercado del sábado",
        "Pizza con amigos",
        "farmacia",
        "regalo para ana",
        "compra17 compra4000 mercado café",
    ] {
        let fines = nota.char_indices().map(|(i, _)| i).skip(1);
        for fin in fines.chain([nota.len()]) {
            let inicio = Instant::now();
            black_box(indice.sugerir(black_box(&nota[..fin]), &categorias));
            peor = peor.max(inicio.elapsed());
            consultas += 1;
        }
    }

    let inicio = Instant::now();
    indice.agregar(gasto("Mercado del sábado", "sub-mercado"));
    let agregar = inicio.elapsed();

    eprintln!(
        "{GASTOS} gastos: construir {construir:?}, peor de {consultas} consultas {peor:?}, agregar {agregar:?}"
    );
    assert!(peor < META, "una consulta tardo {peor:?}");
    if !cfg!(debug_assertions) {
        assert!(construir < META, "construir tardo {construir:?}");
    }
    assert!(agregar < META, "agregar tardo {agregar:?}");
    assert!(indice.sugerir("mercado", &categorias).is_some());
}
