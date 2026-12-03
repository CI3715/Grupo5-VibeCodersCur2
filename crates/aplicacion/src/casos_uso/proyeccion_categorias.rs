use std::collections::{HashMap, HashSet};

use dominio::libro::TipoMovimiento;

use crate::puertos::{DatosEvento, EventoLibro};

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::categorias::categorias_de_fabrica;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoriaProyectada {
    pub id: String,
    pub nombre: String,
    pub tipo: TipoMovimiento,
    pub padre_id: Option<String>,
    pub archivada: bool,
    pub eliminada: bool,
    pub duplicada: bool,
}

pub(crate) fn normalizar_nombre(nombre: &str) -> String {
    nombre
        .nfd()
        .filter(|caracter| !is_combining_mark(*caracter))
        .flat_map(|caracter| caracter.to_lowercase())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Reconstruye las categorías sin modificar ningún evento original.
pub fn proyectar_categorias(eventos: &[EventoLibro]) -> Vec<CategoriaProyectada> {
    let mut categorias: HashMap<String, CategoriaProyectada> = HashMap::new();

    // Incorporamos las categorías de fábrica.
    for categoria in categorias_de_fabrica() {
        let id = categoria.id().valor().to_string();

        categorias.insert(
            id.clone(),
            CategoriaProyectada {
                id,
                nombre: categoria.nombre().to_string(),
                tipo: categoria.tipo(),
                padre_id: None,
                archivada: false,
                eliminada: false,
                duplicada: false,
            },
        );
    }

    // Nunca dependemos del orden en que llegaron los eventos.
    let mut ordenados: Vec<_> = eventos.iter().collect();

    ordenados.sort_by(|a, b| {
        (&a.momento, &a.dispositivo_origen, &a.id).cmp(&(&b.momento, &b.dispositivo_origen, &b.id))
    });

    // Primera pasada: registrar todas las categorías.
    // Esto permite reconocer padres creados desde otro dispositivo.
    for evento in &ordenados {
        if let DatosEvento::CategoriaCreada(datos) = &evento.datos {
            categorias
                .entry(datos.categoria_id.clone())
                .or_insert_with(|| CategoriaProyectada {
                    id: datos.categoria_id.clone(),
                    nombre: datos.nombre.clone(),
                    tipo: datos.tipo,
                    padre_id: datos.padre_id.clone(),
                    archivada: false,
                    eliminada: false,
                    duplicada: false,
                });
        }
    }

    // Segunda pasada: aplicar los cambios en orden determinista.
    for evento in &ordenados {
        match &evento.datos {
            DatosEvento::CategoriaRenombrada(datos) => {
                if let Some(categoria) = categorias.get_mut(&datos.categoria_id) {
                    categoria.nombre = datos.nombre.clone();
                }
            }

            DatosEvento::CategoriaArchivada(datos) => {
                if let Some(categoria) = categorias.get_mut(&datos.categoria_id) {
                    categoria.archivada = true;
                }
            }

            DatosEvento::CategoriaEliminada(datos) => {
                if let Some(categoria) = categorias.get_mut(&datos.categoria_id) {
                    categoria.eliminada = true;
                }
            }

            _ => {}
        }
    }

    // Identificamos las categorías que tienen referencias históricas.
    // No importa si el movimiento o presupuesto llegó después
    // de la eliminación por una sincronización.
    let mut referenciadas: HashSet<String> = HashSet::new();

    for evento in eventos {
        match &evento.datos {
            DatosEvento::MovimientoRegistrado(datos) => {
                referenciadas.insert(datos.categoria_id.clone());
            }

            DatosEvento::PresupuestoDefinido(datos) => {
                referenciadas.insert(datos.categoria_id.clone());
            }

            DatosEvento::PresupuestoQuitado(datos) => {
                referenciadas.insert(datos.categoria_id.clone());
            }

            _ => {}
        }
    }

    // Una subcategoría también conserva una referencia a su padre.
    for categoria in categorias.values() {
        if let Some(padre_id) = &categoria.padre_id {
            if !categoria.eliminada || referenciadas.contains(&categoria.id) {
                referenciadas.insert(padre_id.clone());
            }
        }
    }

    // Si se eliminó una categoría que todavía tiene referencias,
    // la conservamos como archivada para proteger el historial.
    for categoria in categorias.values_mut() {
        if categoria.eliminada && referenciadas.contains(&categoria.id) {
            categoria.archivada = true;
        }
    }

    // Archivar una categoría también afecta a sus subcategorías.
    let no_disponibles: HashSet<String> = categorias
        .values()
        .filter(|categoria| categoria.archivada || categoria.eliminada)
        .map(|categoria| categoria.id.clone())
        .collect();

    for categoria in categorias.values_mut() {
        if categoria
            .padre_id
            .as_ref()
            .is_some_and(|id| no_disponibles.contains(id))
        {
            categoria.archivada = true;
        }
    }

    // Devolvemos un orden estable también para la interfaz.
    let mut resultado: Vec<_> = categorias.into_values().collect();

    resultado.sort_by(|a, b| (&a.padre_id, &a.nombre, &a.id).cmp(&(&b.padre_id, &b.nombre, &b.id)));

    // Agrupamos las categorías activas por padre y nombre normalizado.
    // Las archivadas o eliminadas no generan conflictos nuevos.
    let mut grupos: HashMap<(Option<String>, String), Vec<usize>> = HashMap::new();

    for (indice, categoria) in resultado.iter().enumerate() {
        if categoria.archivada || categoria.eliminada {
            continue;
        }

        let clave = (
            categoria.padre_id.clone(),
            normalizar_nombre(&categoria.nombre),
        );

        grupos.entry(clave).or_default().push(indice);
    }

    // Si hay dos o más hermanas con el mismo nombre,
    // las conservamos y señalamos todas como duplicadas.
    for indices in grupos.values() {
        if indices.len() > 1 {
            for &indice in indices {
                resultado[indice].duplicada = true;
            }
        }
    }

    resultado
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominio::libro::{
        CategoriaArchivada, CategoriaCreada, CategoriaEliminada, CategoriaRenombrada,
        MovimientoRegistrado,
    };

    fn evento(id: &str, momento: &str, datos: DatosEvento) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: momento.to_string(),
            dispositivo_origen: "test".to_string(),
            datos,
        }
    }

    fn crear(id: &str, nombre: &str, padre_id: Option<&str>) -> DatosEvento {
        DatosEvento::CategoriaCreada(CategoriaCreada {
            categoria_id: id.to_string(),
            nombre: nombre.to_string(),
            tipo: TipoMovimiento::Gasto,
            padre_id: padre_id.map(str::to_string),
        })
    }

    #[test]
    fn detecta_hermanas_duplicadas_y_resuelve_al_archivar() {
        let mut eventos = vec![
            evento(
                "e-1",
                "2026-11-01T10:00:00Z",
                crear("cat-a", "Café", Some("cat-alimentacion")),
            ),
            evento(
                "e-2",
                "2026-11-01T11:00:00Z",
                crear("cat-b", "CAFE", Some("cat-alimentacion")),
            ),
            evento(
                "e-3",
                "2026-11-01T12:00:00Z",
                crear("cat-c", "Cafe", Some("cat-transporte")),
            ),
        ];

        let categorias = proyectar_categorias(&eventos);

        assert!(
            categorias
                .iter()
                .find(|c| c.id == "cat-a")
                .unwrap()
                .duplicada
        );
        assert!(
            categorias
                .iter()
                .find(|c| c.id == "cat-b")
                .unwrap()
                .duplicada
        );
        assert!(
            !categorias
                .iter()
                .find(|c| c.id == "cat-c")
                .unwrap()
                .duplicada
        );

        eventos.push(evento(
            "e-4",
            "2026-11-02T10:00:00Z",
            DatosEvento::CategoriaArchivada(CategoriaArchivada {
                categoria_id: "cat-b".to_string(),
            }),
        ));

        let categorias = proyectar_categorias(&eventos);

        assert!(
            !categorias
                .iter()
                .find(|c| c.id == "cat-a")
                .unwrap()
                .duplicada
        );
        assert!(
            !categorias
                .iter()
                .find(|c| c.id == "cat-b")
                .unwrap()
                .duplicada
        );
    }

    #[test]
    fn reconstruye_en_orden_y_archiva_subcategorias() {
        // Los eventos se reciben desordenados.
        let eventos = vec![
            evento(
                "e-2",
                "2026-11-02T10:00:00Z",
                DatosEvento::CategoriaRenombrada(CategoriaRenombrada {
                    categoria_id: "cat-mercado".to_string(),
                    nombre: "Compras".to_string(),
                }),
            ),
            evento(
                "e-3",
                "2026-11-03T10:00:00Z",
                DatosEvento::CategoriaArchivada(CategoriaArchivada {
                    categoria_id: "cat-alimentacion".to_string(),
                }),
            ),
            evento(
                "e-1",
                "2026-11-01T10:00:00Z",
                crear("cat-mercado", "Mercado", Some("cat-alimentacion")),
            ),
        ];

        let categorias = proyectar_categorias(&eventos);
        let mercado = categorias.iter().find(|c| c.id == "cat-mercado").unwrap();

        assert_eq!(mercado.nombre, "Compras");
        assert!(mercado.archivada);
    }

    #[test]
    fn categoria_eliminada_con_movimiento_se_conserva_archivada() {
        let eventos = vec![
            evento(
                "e-1",
                "2026-11-01T10:00:00Z",
                crear("cat-mascotas", "Mascotas", None),
            ),
            evento(
                "e-2",
                "2026-11-02T10:00:00Z",
                DatosEvento::CategoriaEliminada(CategoriaEliminada {
                    categoria_id: "cat-mascotas".to_string(),
                }),
            ),
            evento(
                "e-3",
                "2026-11-03T10:00:00Z",
                DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "mov-1".to_string(),
                    cuenta_id: "cuenta-1".to_string(),
                    tipo: TipoMovimiento::Gasto,
                    monto: "50.00".to_string(),
                    fecha: "2026-11-03".to_string(),
                    categoria_id: "cat-mascotas".to_string(),
                    nota: None,
                }),
            ),
        ];

        let categorias = proyectar_categorias(&eventos);
        let mascotas = categorias.iter().find(|c| c.id == "cat-mascotas").unwrap();

        assert!(mascotas.eliminada);
        assert!(mascotas.archivada);
        assert_eq!(mascotas.nombre, "Mascotas");
    }

    #[test]
    fn normaliza_acentos_mayusculas_y_ene() {
        assert_eq!(normalizar_nombre("  CAFÉ  DEL  NIÑO "), "cafe del nino");
    }
}
