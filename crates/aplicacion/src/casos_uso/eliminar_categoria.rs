use std::collections::HashSet;

use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::CategoriaEliminada;

use super::proyeccion_categorias::proyectar_categorias;

/// Errores que puede producir la eliminación.
#[derive(Debug)]
pub enum ErrorEliminarCategoria<E> {
    CategoriaNoExiste,
    TieneMovimientos,
    TienePresupuestos,
    TieneSubcategorias,
    Almacen(E),
}

impl<E> ErrorEliminarCategoria<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::CategoriaNoExiste
            | Self::TieneMovimientos
            | Self::TienePresupuestos
            | Self::TieneSubcategorias => Some("id"),

            Self::Almacen(_) => None,
        }
    }

    /// Indica si la interfaz debe ofrecer archivar
    /// la categoría en lugar de eliminarla.
    pub fn ofrecer_archivar(&self) -> bool {
        matches!(
            self,
            Self::TieneMovimientos | Self::TienePresupuestos | Self::TieneSubcategorias
        )
    }
}

/// Elimina lógicamente una categoría sin borrar eventos anteriores.
pub struct EliminarCategoria<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    almacen: &'a mut A,
    reloj: &'a R,
    generador_ids: &'a G,
    dispositivo: &'a D,
}

impl<'a, A, R, G, D> EliminarCategoria<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    pub fn nuevo(
        almacen: &'a mut A,
        reloj: &'a R,
        generador_ids: &'a G,
        dispositivo: &'a D,
    ) -> Self {
        Self {
            almacen,
            reloj,
            generador_ids,
            dispositivo,
        }
    }

    /// Devuelve true si genera un evento de eliminación.
    /// Devuelve false si ya estaba eliminada.
    pub fn ejecutar(
        &mut self,
        categoria_id: &str,
    ) -> Result<bool, ErrorEliminarCategoria<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorEliminarCategoria::Almacen)?;

        let categorias = proyectar_categorias(&eventos);

        let categoria = categorias
            .iter()
            .find(|c| c.id == categoria_id)
            .ok_or(ErrorEliminarCategoria::CategoriaNoExiste)?;

        // La operación es idempotente.
        if categoria.eliminada {
            return Ok(false);
        }

        // No eliminamos una categoría que tenga hijos.
        // Primero deben resolverse sus subcategorías.
        let tiene_subcategorias = categorias
            .iter()
            .any(|c| c.padre_id.as_deref() == Some(categoria_id) && (!c.eliminada || c.archivada));

        if tiene_subcategorias {
            return Err(ErrorEliminarCategoria::TieneSubcategorias);
        }

        // Verificamos TODOS los movimientos históricos,
        // no solamente los del mes actual.
        let tiene_movimientos = eventos.iter().any(|evento| match &evento.datos {
            DatosEvento::MovimientoRegistrado(datos) => datos.categoria_id == categoria_id,

            _ => false,
        });

        if tiene_movimientos {
            return Err(ErrorEliminarCategoria::TieneMovimientos);
        }

        // Obtenemos los grupos que realmente tienen gastos
        // aplicados al libro personal.
        let grupos_con_gastos: HashSet<&str> = eventos
            .iter()
            .filter_map(|evento| match &evento.datos {
                DatosEvento::GastoDeGrupoAplicado(datos) => Some(datos.grupo_id.as_str()),
                _ => None,
            })
            .collect();

        // Revisamos la categoría asignada a cada grupo.
        for grupo_id in grupos_con_gastos {
            let asignada = self
                .almacen
                .categoria_de_grupo(grupo_id)
                .map_err(ErrorEliminarCategoria::Almacen)?;

            // Sin asignación explícita, se utiliza la categoría
            // de fábrica "Otros gastos".
            let categoria_efectiva = asignada.as_deref().unwrap_or("cat-otros-gastos");

            if categoria_efectiva == categoria_id {
                return Err(ErrorEliminarCategoria::TieneMovimientos);
            }
        }

        // Un presupuesto usado alguna vez impide eliminar,
        // aunque posteriormente se haya quitado.
        let tiene_presupuestos = eventos.iter().any(|evento| match &evento.datos {
            DatosEvento::PresupuestoDefinido(datos) => datos.categoria_id == categoria_id,

            DatosEvento::PresupuestoQuitado(datos) => datos.categoria_id == categoria_id,

            _ => false,
        });

        if tiene_presupuestos {
            return Err(ErrorEliminarCategoria::TienePresupuestos);
        }

        // No borramos CategoriaCreada ni otros eventos.
        // Registramos únicamente una eliminación lógica.
        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::CategoriaEliminada(CategoriaEliminada {
                categoria_id: categoria_id.to_string(),
            }),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorEliminarCategoria::Almacen)?;

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    use dominio::libro::{
        CategoriaCreada, GastoDeGrupoAplicado, MovimientoRegistrado, PresupuestoDefinido,
        PresupuestoQuitado, TipoMovimiento,
    };

    fn evento(id: &str, datos: DatosEvento) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-12-01T10:00:00Z".to_string(),
            dispositivo_origen: "laptop".to_string(),
            datos,
        }
    }

    #[test]
    fn elimina_categoria_sin_historial_y_es_idempotente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento(
                "e-crear",
                DatosEvento::CategoriaCreada(CategoriaCreada {
                    categoria_id: "cat-mascotas".to_string(),
                    nombre: "Mascotas".to_string(),
                    tipo: TipoMovimiento::Gasto,
                    padre_id: None,
                }),
            ))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec!["e-eliminar".to_string()]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let mut caso = EliminarCategoria::nuevo(&mut almacen, &reloj, &ids, &dispositivo);

        assert!(caso.ejecutar("cat-mascotas").unwrap());
        assert!(!caso.ejecutar("cat-mascotas").unwrap());

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 2);

        assert!(eventos.iter().any(|e| {
            matches!(
                &e.datos,
                DatosEvento::CategoriaEliminada(d)
                    if d.categoria_id == "cat-mascotas"
            )
        }));

        let categorias = proyectar_categorias(&eventos);
        let mascotas = categorias.iter().find(|c| c.id == "cat-mascotas").unwrap();

        assert!(mascotas.eliminada);
    }

    #[test]
    fn no_elimina_categoria_con_movimientos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento(
                "e-gasto",
                DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                    movimiento_id: "mov-1".to_string(),
                    cuenta_id: "cuenta-1".to_string(),
                    tipo: TipoMovimiento::Gasto,
                    monto: "50.00".to_string(),
                    fecha: "2026-11-20".to_string(),
                    categoria_id: "cat-alimentacion".to_string(),
                    nota: None,
                }),
            ))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let error = EliminarCategoria::nuevo(&mut almacen, &reloj, &ids, &dispositivo)
            .ejecutar("cat-alimentacion")
            .unwrap_err();

        assert!(error.ofrecer_archivar());

        assert!(matches!(error, ErrorEliminarCategoria::TieneMovimientos));

        assert_eq!(almacen.listar().unwrap().len(), 1);
    }

    #[test]
    fn no_elimina_si_tuvo_un_presupuesto_ya_quitado() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento(
                "p-1",
                DatosEvento::PresupuestoDefinido(PresupuestoDefinido {
                    categoria_id: "cat-alimentacion".to_string(),
                    limite: "60000.00".to_string(),
                    moneda: "VES".to_string(),
                    umbral: "0.8".to_string(),
                    desde_mes: "2026-11".to_string(),
                }),
            ))
            .unwrap();

        almacen
            .guardar(evento(
                "p-2",
                DatosEvento::PresupuestoQuitado(PresupuestoQuitado {
                    categoria_id: "cat-alimentacion".to_string(),
                    desde_mes: Some("2026-12".to_string()),
                }),
            ))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let error = EliminarCategoria::nuevo(&mut almacen, &reloj, &ids, &dispositivo)
            .ejecutar("cat-alimentacion")
            .unwrap_err();

        assert!(matches!(error, ErrorEliminarCategoria::TienePresupuestos));

        // No se perdió ni se agregó ningún evento.
        assert_eq!(almacen.listar().unwrap().len(), 2);
    }

    #[test]
    fn no_elimina_padre_con_subcategorias_activas() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(evento(
                "e-hijo",
                DatosEvento::CategoriaCreada(CategoriaCreada {
                    categoria_id: "cat-mercado".to_string(),
                    nombre: "Mercado".to_string(),
                    tipo: TipoMovimiento::Gasto,
                    padre_id: Some("cat-alimentacion".to_string()),
                }),
            ))
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let error = EliminarCategoria::nuevo(&mut almacen, &reloj, &ids, &dispositivo)
            .ejecutar("cat-alimentacion")
            .unwrap_err();

        assert!(matches!(error, ErrorEliminarCategoria::TieneSubcategorias));
    }

    #[test]
    fn gastos_de_grupo_impiden_eliminar_su_categoria() {
        for (categoria_id, asignada) in [
            ("cat-transporte", Some("cat-transporte")),
            ("cat-otros-gastos", None),
        ] {
            let mut almacen = AlmacenEventosMemoria::nuevo();

            almacen
                .guardar(evento(
                    "e-grupo",
                    DatosEvento::GastoDeGrupoAplicado(GastoDeGrupoAplicado {
                        origen_id: "origen-1".to_string(),
                        cuenta_id: "cuenta-1".to_string(),
                        grupo_id: "grupo-viaje".to_string(),
                        grupo_nombre: "Viaje".to_string(),
                        gasto_id: "gasto-1".to_string(),
                        concepto: "Cena".to_string(),
                        monto: "10.00".to_string(),
                        fecha: "2026-12-01".to_string(),
                        con_residuo: false,
                    }),
                ))
                .unwrap();

            almacen.asignar_categoria_a_grupo("grupo-viaje", asignada);

            let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
            let ids = GeneradorIdsFalso::nuevo(vec![]);
            let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

            let error = EliminarCategoria::nuevo(&mut almacen, &reloj, &ids, &dispositivo)
                .ejecutar(categoria_id)
                .unwrap_err();

            assert!(matches!(error, ErrorEliminarCategoria::TieneMovimientos));
            assert_eq!(almacen.listar().unwrap().len(), 1);
        }
    }
}
