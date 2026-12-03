// Propiedades: determinismo, archivadas, motivo y lo que confirma el usuario

mod comun;

use comun::{categorias, gasto};
use proptest::prelude::*;
use proptest::sample::Index;
use sugerencia::{
    CategoriaActiva, GastoHistorial, IndiceSugerencias, normalizar, palabras_significativas,
};

/// Palabras que se repiten mucho, con acentos, mayusculas y vacias.
const PALABRAS: &[&str] = &[
    "Mercado",
    "mercado",
    "SÁBADO",
    "sabado",
    "Pizza",
    "amigos",
    "gasolina",
    "Bomba",
    "farmacia",
    "Farmácia",
    "delivery",
    "sushi",
    "regalo",
    "Ana",
    "cine",
    "luz",
    "pan",
    "con",
    "para",
    "de",
    "café",
    "Año",
    "¡!",
];

fn nota() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(PALABRAS), 1..4)
        .prop_map(|palabras| palabras.join(" "))
}

fn historial() -> impl Strategy<Value = Vec<GastoHistorial>> {
    let ids: Vec<String> = categorias().into_iter().map(|c| c.id).collect();
    prop::collection::vec((nota(), prop::sample::select(ids)), 0..30).prop_map(|gastos| {
        gastos
            .into_iter()
            .map(|(nota, id)| gasto(&nota, &id))
            .collect()
    })
}

/// Un subconjunto de las categorias, en cualquier orden.
fn activas() -> impl Strategy<Value = Vec<CategoriaActiva>> {
    let todas = categorias();
    let cantidad = todas.len();
    prop::sample::subsequence(todas, 0..=cantidad).prop_shuffle()
}

fn id(sugerencia: Option<sugerencia::Sugerencia>) -> Option<String> {
    sugerencia.map(|sugerencia| sugerencia.categoria_id)
}

proptest! {
    #[test]
    fn mismo_libro_y_mismo_texto_misma_sugerencia(
        historial in historial(),
        activas in activas(),
        texto in nota(),
    ) {
        let una = IndiceSugerencias::construir(historial.clone()).sugerir(&texto, &activas);
        let mut invertidas = activas.clone();
        invertidas.reverse();
        let otra = IndiceSugerencias::construir(historial).sugerir(&texto, &invertidas);

        prop_assert_eq!(una, otra);
    }

    #[test]
    fn construir_de_una_vez_o_agregando_da_lo_mismo(
        historial in historial(),
        corte in any::<Index>(),
        activas in activas(),
        texto in nota(),
    ) {
        let corte = corte.index(historial.len() + 1);
        let mut por_partes = IndiceSugerencias::construir(historial[..corte].to_vec());
        for gasto in &historial[corte..] {
            por_partes.agregar(gasto.clone());
        }

        prop_assert_eq!(
            IndiceSugerencias::construir(historial).sugerir(&texto, &activas),
            por_partes.sugerir(&texto, &activas)
        );
    }

    #[test]
    fn nunca_sugiere_una_categoria_que_no_esta_activa(
        historial in historial(),
        activas in activas(),
        texto in nota(),
    ) {
        if let Some(id) = id(IndiceSugerencias::construir(historial).sugerir(&texto, &activas)) {
            prop_assert!(activas.iter().any(|categoria| categoria.id == id), "sugirio {}", id);
        }
    }

    #[test]
    fn otros_gastos_solo_si_el_usuario_ya_la_uso(
        historial in historial(),
        activas in activas(),
        texto in nota(),
    ) {
        let usada = historial.iter().any(|gasto| gasto.categoria_id == "cat-otros-gastos");
        let sugerida = id(IndiceSugerencias::construir(historial).sugerir(&texto, &activas));

        prop_assert!(usada || sugerida.as_deref() != Some("cat-otros-gastos"));
    }

    #[test]
    fn el_motivo_es_verdadero(
        historial in historial(),
        activas in activas(),
        texto in nota(),
    ) {
        let Some(sugerencia) = IndiceSugerencias::construir(historial.clone()).sugerir(&texto, &activas) else {
            return Ok(());
        };
        let palabras = palabras_significativas(&texto);

        if let Some(nota) = sugerencia.motivo.strip_prefix("la usaste en '").and_then(|m| m.strip_suffix('\'')) {
            // Un gasto de esa categoria con esa nota, que coincide con el texto
            let coincide = historial.iter().any(|gasto| {
                gasto.categoria_id == sugerencia.categoria_id
                    && gasto.nota.trim() == nota
                    && (normalizar(&gasto.nota) == normalizar(&texto)
                        || palabras_significativas(&gasto.nota).iter().any(|p| palabras.contains(p)))
            });
            prop_assert!(coincide, "motivo falso: {}", sugerencia.motivo);
        } else if let Some(palabra) = sugerencia.motivo.strip_prefix("por la palabra '").and_then(|m| m.strip_suffix('\'')) {
            prop_assert!(palabras.iter().any(|p| p == palabra), "{} no esta en el texto", palabra);
        } else {
            prop_assert!(false, "motivo desconocido: {}", sugerencia.motivo);
        }
    }

    #[test]
    fn lo_confirmado_con_un_texto_nuevo_gana_la_proxima_vez(
        historial in historial(),
        activas in activas(),
        elegida in any::<Index>(),
        texto in nota(),
    ) {
        let normalizado = normalizar(&texto);
        prop_assume!(!normalizado.is_empty() && !activas.is_empty());
        prop_assume!(historial.iter().all(|gasto| normalizar(&gasto.nota) != normalizado));
        let elegida = &activas[elegida.index(activas.len())].id;

        let mut indice = IndiceSugerencias::construir(historial);
        indice.agregar(gasto(&texto, elegida));

        prop_assert_eq!(id(indice.sugerir(&texto, &activas)), Some(elegida.clone()));
    }
}
