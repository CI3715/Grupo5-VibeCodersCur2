use std::collections::HashMap;

use crate::diccionario;
use crate::normalizar::{normalizar, palabras_de};
use crate::tipos::{CategoriaActiva, GastoHistorial, Sugerencia};

/// Historial indexado: cada consulta no depende de su tamano.
#[derive(Debug, Clone)]
pub struct IndiceSugerencias {
    /// Nota original de cada gasto, por posicion en el historial.
    notas: Vec<String>,
    /// Ids de categoria del historial; `Uso::categoria` es su posicion aqui.
    categorias: Vec<String>,
    numeros: HashMap<String, usize>,
    /// Texto normalizado -> uso de cada categoria.
    exactos: HashMap<String, Vec<Uso>>,
    /// Palabra significativa -> uso de cada categoria.
    por_palabra: HashMap<String, Vec<Uso>>,
}

/// Cuantos gastos de la categoria coinciden y la posicion del mas reciente.
#[derive(Debug, Clone, Copy)]
struct Uso {
    categoria: usize,
    veces: usize,
    ultimo: usize,
}

impl IndiceSugerencias {
    /// Recibe el historial en el orden determinista del libro, del mas viejo al mas nuevo.
    pub fn construir(historial: impl IntoIterator<Item = GastoHistorial>) -> IndiceSugerencias {
        let mut indice = IndiceSugerencias {
            notas: Vec::new(),
            categorias: Vec::new(),
            numeros: HashMap::new(),
            exactos: HashMap::new(),
            por_palabra: HashMap::new(),
        };
        for gasto in historial {
            indice.agregar(gasto);
        }
        indice
    }

    /// Agrega un gasto como el mas reciente.
    pub fn agregar(&mut self, gasto: GastoHistorial) {
        let categoria = self.numero(gasto.categoria_id);
        let posicion = self.notas.len();
        let normalizado = normalizar(&gasto.nota);

        for palabra in palabras_de(&normalizado) {
            let usos = match self.por_palabra.get_mut(palabra) {
                Some(usos) => usos,
                None => self.por_palabra.entry(palabra.to_string()).or_default(),
            };
            contar(usos, categoria, posicion);
        }
        contar(
            self.exactos.entry(normalizado).or_default(),
            categoria,
            posicion,
        );
        self.notas.push(gasto.nota.trim().to_string());
    }

    /// Sugiere una categoria de `categorias` para el texto, o ninguna.
    pub fn sugerir(&self, texto: &str, categorias: &[CategoriaActiva]) -> Option<Sugerencia> {
        let normalizado = normalizar(texto);
        if normalizado.is_empty() {
            return None;
        }
        let activas: HashMap<&str, &CategoriaActiva> = categorias
            .iter()
            .map(|categoria| (categoria.id.as_str(), categoria))
            .collect();

        // Paso 1: coincidencia exacta
        if let Some(usos) = self.exactos.get(&normalizado)
            && let Some(sugerencia) = self.elegir(usos.iter().copied(), &activas)
        {
            return Some(sugerencia);
        }

        // Paso 2: suma de palabras compartidas por categoria
        let palabras = palabras_de(&normalizado);
        let mut puntajes: HashMap<usize, Uso> = HashMap::new();
        for palabra in &palabras {
            for uso in self.por_palabra.get(*palabra).into_iter().flatten() {
                let puntaje = puntajes.entry(uso.categoria).or_insert(Uso {
                    categoria: uso.categoria,
                    veces: 0,
                    ultimo: 0,
                });
                puntaje.veces += uso.veces;
                puntaje.ultimo = puntaje.ultimo.max(uso.ultimo);
            }
        }
        if let Some(sugerencia) = self.elegir(puntajes.into_values(), &activas) {
            return Some(sugerencia);
        }

        // Paso 3: diccionario de fabrica
        let (categoria, palabra) = diccionario::buscar(&palabras, &activas)?;
        Some(Sugerencia {
            categoria_id: categoria.id.clone(),
            ruta: ruta(categoria, &activas),
            motivo: format!("por la palabra '{palabra}'"),
        })
    }

    fn numero(&mut self, categoria_id: String) -> usize {
        if let Some(numero) = self.numeros.get(&categoria_id) {
            return *numero;
        }
        let numero = self.categorias.len();
        self.categorias.push(categoria_id.clone());
        self.numeros.insert(categoria_id, numero);
        numero
    }

    // Gana la activa con mas coincidencias; empate: la coincidencia mas reciente
    fn elegir(
        &self,
        candidatas: impl Iterator<Item = Uso>,
        activas: &HashMap<&str, &CategoriaActiva>,
    ) -> Option<Sugerencia> {
        let (categoria, uso) = candidatas
            .filter_map(|uso| {
                let id = self.categorias[uso.categoria].as_str();
                activas.get(id).map(|categoria| (*categoria, uso))
            })
            .max_by_key(|(_, uso)| (uso.veces, uso.ultimo))?;

        Some(Sugerencia {
            categoria_id: categoria.id.clone(),
            ruta: ruta(categoria, activas),
            motivo: format!("la usaste en '{}'", self.notas[uso.ultimo]),
        })
    }
}

fn contar(usos: &mut Vec<Uso>, categoria: usize, posicion: usize) {
    match usos.iter_mut().find(|uso| uso.categoria == categoria) {
        Some(uso) => {
            uso.veces += 1;
            uso.ultimo = posicion;
        }
        None => usos.push(Uso {
            categoria,
            veces: 1,
            ultimo: posicion,
        }),
    }
}

fn ruta(categoria: &CategoriaActiva, activas: &HashMap<&str, &CategoriaActiva>) -> String {
    match categoria
        .padre_id
        .as_deref()
        .and_then(|padre| activas.get(padre))
    {
        Some(padre) => format!("{} > {}", padre.nombre, categoria.nombre),
        None => categoria.nombre.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn categoria(id: &str, nombre: &str, padre_id: Option<&str>) -> CategoriaActiva {
        CategoriaActiva {
            id: id.to_string(),
            nombre: nombre.to_string(),
            padre_id: padre_id.map(str::to_string),
        }
    }

    fn gasto(nota: &str, categoria_id: &str) -> GastoHistorial {
        GastoHistorial {
            nota: nota.to_string(),
            categoria_id: categoria_id.to_string(),
        }
    }

    fn categorias() -> Vec<CategoriaActiva> {
        vec![
            categoria("cat-alimentacion", "Alimentación", None),
            categoria("sub-mercado", "Mercado", Some("cat-alimentacion")),
            categoria("sub-restaurantes", "Restaurantes", Some("cat-alimentacion")),
            categoria("cat-transporte", "Transporte", None),
            categoria("sub-gasolina", "Gasolina", Some("cat-transporte")),
            categoria("cat-hogar", "Hogar", None),
            categoria("cat-salud", "Salud", None),
        ]
    }

    fn sin(ids: &[&str]) -> Vec<CategoriaActiva> {
        categorias()
            .into_iter()
            .filter(|categoria| !ids.contains(&categoria.id.as_str()))
            .collect()
    }

    fn sugerida(indice: &IndiceSugerencias, texto: &str) -> Option<String> {
        indice
            .sugerir(texto, &categorias())
            .map(|sugerencia| sugerencia.categoria_id)
    }

    #[test]
    fn coincidencia_exacta_tras_normalizar_con_ruta_y_motivo() {
        let indice = IndiceSugerencias::construir([gasto("Mercado del sábado", "sub-mercado")]);

        let sugerencia = indice.sugerir("MERCADO DEL SÁBADO", &categorias()).unwrap();

        assert_eq!(
            sugerencia,
            Sugerencia {
                categoria_id: "sub-mercado".to_string(),
                ruta: "Alimentación > Mercado".to_string(),
                motivo: "la usaste en 'Mercado del sábado'".to_string(),
            }
        );
    }

    #[test]
    fn la_exacta_elige_la_categoria_con_mas_gastos() {
        let indice = IndiceSugerencias::construir([
            gasto("Café", "cat-hogar"),
            gasto("café", "cat-hogar"),
            gasto("Cafe", "sub-restaurantes"),
        ]);

        assert_eq!(sugerida(&indice, "cafe").as_deref(), Some("cat-hogar"));
    }

    #[test]
    fn la_exacta_va_antes_que_las_palabras() {
        let indice = IndiceSugerencias::construir([
            gasto("Mercado del sábado", "sub-mercado"),
            gasto("Mercado chino", "sub-mercado"),
            gasto("Mercado", "cat-hogar"),
        ]);

        assert_eq!(sugerida(&indice, "mercado").as_deref(), Some("cat-hogar"));
    }

    #[test]
    fn palabra_en_comun_con_el_historial() {
        let indice = IndiceSugerencias::construir([
            gasto("Mercado del sábado", "sub-mercado"),
            gasto("Gasolina bomba Las Mercedes", "sub-gasolina"),
        ]);

        let sugerencia = indice.sugerir("gasolina", &categorias()).unwrap();

        assert_eq!(sugerencia.ruta, "Transporte > Gasolina");
        assert_eq!(
            sugerencia.motivo,
            "la usaste en 'Gasolina bomba Las Mercedes'"
        );
        assert_eq!(sugerida(&indice, "mercado").as_deref(), Some("sub-mercado"));
    }

    #[test]
    fn gana_la_suma_de_palabras_compartidas_por_categoria() {
        // Hogar suma 3 (tres gastos con una palabra); Restaurantes, 2 (un gasto con dos)
        let indice = IndiceSugerencias::construir([
            gasto("Pizza familiar grande", "sub-restaurantes"),
            gasto("Pizza", "cat-hogar"),
            gasto("pizza congelada", "cat-hogar"),
            gasto("Pizza y refresco", "cat-hogar"),
        ]);

        assert_eq!(
            sugerida(&indice, "pizza familiar").as_deref(),
            Some("cat-hogar")
        );
    }

    #[test]
    fn el_empate_lo_gana_la_coincidencia_mas_reciente() {
        let primero_hogar = IndiceSugerencias::construir([
            gasto("Pizza con amigos", "cat-hogar"),
            gasto("Pizza familiar", "sub-restaurantes"),
        ]);
        let primero_restaurantes = IndiceSugerencias::construir([
            gasto("Pizza familiar", "sub-restaurantes"),
            gasto("Pizza con amigos", "cat-hogar"),
        ]);

        assert_eq!(
            sugerida(&primero_hogar, "pizza grande").as_deref(),
            Some("sub-restaurantes")
        );
        assert_eq!(
            sugerida(&primero_restaurantes, "pizza grande").as_deref(),
            Some("cat-hogar")
        );
    }

    #[test]
    fn el_empate_no_mira_usos_que_no_coinciden() {
        // Hogar se uso despues, pero no con "pizza"
        let indice = IndiceSugerencias::construir([
            gasto("Pizza con amigos", "cat-hogar"),
            gasto("Pizza familiar", "sub-restaurantes"),
            gasto("Bombillos", "cat-hogar"),
        ]);

        assert_eq!(
            sugerida(&indice, "pizza grande").as_deref(),
            Some("sub-restaurantes")
        );
    }

    #[test]
    fn el_motivo_cita_la_nota_coincidente_mas_reciente() {
        let indice = IndiceSugerencias::construir([
            gasto("mercado del sabado", "sub-mercado"),
            gasto("  Mercado del Sábado!  ", "sub-mercado"),
            gasto("Mercado chino", "sub-mercado"),
        ]);

        let exacta = indice.sugerir("Mercado del sábado", &categorias()).unwrap();
        let palabra = indice.sugerir("mercado", &categorias()).unwrap();

        assert_eq!(exacta.motivo, "la usaste en 'Mercado del Sábado!'");
        assert_eq!(palabra.motivo, "la usaste en 'Mercado chino'");
    }

    #[test]
    fn el_motivo_por_palabras_mira_todas_las_palabras_del_texto() {
        let indice = IndiceSugerencias::construir([
            gasto("Pan grande", "sub-mercado"),
            gasto("Mercado chino", "sub-mercado"),
        ]);

        assert_eq!(
            indice
                .sugerir("mercado y pan", &categorias())
                .unwrap()
                .motivo,
            "la usaste en 'Mercado chino'"
        );
    }

    #[test]
    fn una_archivada_cede_ante_la_siguiente_activa() {
        let indice = IndiceSugerencias::construir([
            gasto("Mercado", "cat-hogar"),
            gasto("Mercado", "cat-hogar"),
            gasto("Mercado", "sub-mercado"),
        ]);

        let sugerencia = indice.sugerir("mercado", &sin(&["cat-hogar"])).unwrap();

        assert_eq!(sugerencia.categoria_id, "sub-mercado");
    }

    #[test]
    fn si_el_paso_no_tiene_activas_sigue_al_siguiente() {
        let indice = IndiceSugerencias::construir([
            gasto("Mercado", "cat-hogar"),
            gasto("Mercado chino", "sub-mercado"),
        ]);

        let sugerencia = indice.sugerir("mercado", &sin(&["cat-hogar"])).unwrap();

        assert_eq!(sugerencia.categoria_id, "sub-mercado");
        assert_eq!(sugerencia.motivo, "la usaste en 'Mercado chino'");
    }

    #[test]
    fn nunca_sugiere_una_archivada() {
        let indice = IndiceSugerencias::construir([gasto("Bombillos", "cat-hogar")]);

        assert_eq!(indice.sugerir("bombillos", &sin(&["cat-hogar"])), None);
    }

    #[test]
    fn sin_coincidencias_no_hay_sugerencia() {
        let indice = IndiceSugerencias::construir([
            gasto("Mercado del sábado", "sub-mercado"),
            gasto("Pizza con amigos", "sub-restaurantes"),
        ]);

        assert_eq!(sugerida(&indice, "regalo para ana"), None);
        assert_eq!(sugerida(&indice, "merc"), None);
        assert_eq!(sugerida(&indice, "  ¡!  "), None);
        assert_eq!(sugerida(&IndiceSugerencias::construir([]), "regalo"), None);
    }

    #[test]
    fn las_palabras_vacias_no_coinciden() {
        let indice = IndiceSugerencias::construir([gasto("Pizza con amigos", "sub-restaurantes")]);

        assert_eq!(sugerida(&indice, "con"), None);
        assert_eq!(sugerida(&indice, "bicicleta con amigas"), None);
    }

    #[test]
    fn sin_historial_decide_el_diccionario() {
        let indice = IndiceSugerencias::construir([]);

        assert_eq!(
            indice.sugerir("Farmacia", &categorias()),
            Some(Sugerencia {
                categoria_id: "cat-salud".to_string(),
                ruta: "Salud".to_string(),
                motivo: "por la palabra 'farmacia'".to_string(),
            })
        );
        assert_eq!(
            indice.sugerir("mercado", &categorias()).unwrap().ruta,
            "Alimentación > Mercado"
        );
    }

    #[test]
    fn el_historial_le_gana_al_diccionario() {
        let indice = IndiceSugerencias::construir([
            gasto("Farmacia", "cat-hogar"),
            gasto("Gasolina de la planta", "cat-hogar"),
        ]);

        assert_eq!(sugerida(&indice, "farmacia").as_deref(), Some("cat-hogar"));
        assert_eq!(sugerida(&indice, "gasolina").as_deref(), Some("cat-hogar"));
    }

    #[test]
    fn si_el_historial_solo_tiene_archivadas_decide_el_diccionario() {
        let indice = IndiceSugerencias::construir([gasto("Farmacia", "cat-hogar")]);

        let sugerencia = indice.sugerir("farmacia", &sin(&["cat-hogar"])).unwrap();

        assert_eq!(sugerencia.categoria_id, "cat-salud");
        assert_eq!(sugerencia.motivo, "por la palabra 'farmacia'");
    }

    #[test]
    fn la_ruta_usa_el_nombre_actual_de_la_categoria() {
        let indice = IndiceSugerencias::construir([gasto("Mercado", "sub-mercado")]);
        let mut renombradas = categorias();
        renombradas[0].nombre = "Comida".to_string();
        renombradas[1].nombre = "Supermercado".to_string();

        let sugerencia = indice.sugerir("mercado", &renombradas).unwrap();

        assert_eq!(sugerencia.ruta, "Comida > Supermercado");
    }

    #[test]
    fn una_de_primer_nivel_no_lleva_padre_en_la_ruta() {
        let indice = IndiceSugerencias::construir([gasto("Bombillos", "cat-hogar")]);

        assert_eq!(
            indice.sugerir("bombillos", &categorias()).unwrap().ruta,
            "Hogar"
        );
    }

    #[test]
    fn agregar_cuenta_como_el_gasto_mas_reciente() {
        let mut indice = IndiceSugerencias::construir([gasto("Farmacia", "cat-hogar")]);

        indice.agregar(gasto("farmacia", "sub-mercado"));

        assert_eq!(
            sugerida(&indice, "farmacia").as_deref(),
            Some("sub-mercado")
        );
        assert_eq!(
            indice.sugerir("farmacia", &categorias()).unwrap().motivo,
            "la usaste en 'farmacia'"
        );
    }

    #[test]
    fn un_texto_sin_letras_no_sugiere_aunque_haya_notas_sin_letras() {
        let indice = IndiceSugerencias::construir([gasto("¡!", "cat-hogar")]);

        assert_eq!(sugerida(&indice, "¿?"), None);
    }
}
