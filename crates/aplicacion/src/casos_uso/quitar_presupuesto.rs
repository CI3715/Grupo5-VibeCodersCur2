use chrono::NaiveDate;
use dominio::libro::PresupuestoQuitado;

use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use super::proyeccion_categorias::proyectar_categorias;
use super::proyeccion_presupuestos::proyectar_presupuestos;

#[derive(Debug)]
pub enum ErrorQuitarPresupuesto<E> {
    CategoriaNoExiste,
    FechaInvalida,
    Almacen(E),
}

impl<E> ErrorQuitarPresupuesto<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::CategoriaNoExiste => Some("categoria_id"),
            Self::FechaInvalida | Self::Almacen(_) => None,
        }
    }
}

pub struct QuitarPresupuesto<'a, A, R, G, D>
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

impl<'a, A, R, G, D> QuitarPresupuesto<'a, A, R, G, D>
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

    /// Devuelve true si registró PresupuestoQuitado.
    /// Devuelve false si no había un presupuesto vigente.
    pub fn ejecutar(
        &mut self,
        categoria_id: &str,
    ) -> Result<bool, ErrorQuitarPresupuesto<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorQuitarPresupuesto::Almacen)?;

        let categorias = proyectar_categorias(&eventos);

        if !categorias.iter().any(|c| c.id == categoria_id) {
            return Err(ErrorQuitarPresupuesto::CategoriaNoExiste);
        }

        // El cambio comienza en el mes actual.
        let hoy = self.reloj.hoy();

        let fecha_actual = NaiveDate::parse_from_str(&hoy, "%Y-%m-%d")
            .map_err(|_| ErrorQuitarPresupuesto::FechaInvalida)?;

        let desde_mes = fecha_actual.format("%Y-%m").to_string();

        // Si ya no existe un presupuesto vigente,
        // evitamos registrar otro evento innecesario.
        let vigentes = proyectar_presupuestos(&eventos, &desde_mes);

        if !vigentes.contains_key(categoria_id) {
            return Ok(false);
        }

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::PresupuestoQuitado(PresupuestoQuitado {
                categoria_id: categoria_id.to_string(),
                desde_mes: Some(desde_mes),
            }),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorQuitarPresupuesto::Almacen)?;

        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };
    use dominio::libro::PresupuestoDefinido;

    #[test]
    fn quitar_presupuesto_conserva_el_historial_y_es_idempotente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen
            .guardar(EventoLibro {
                id: "p-1".to_string(),
                momento: "2026-11-01T10:00:00Z".to_string(),
                dispositivo_origen: "laptop".to_string(),
                datos: DatosEvento::PresupuestoDefinido(PresupuestoDefinido {
                    categoria_id: "cat-alimentacion".to_string(),
                    limite: "60000.00".to_string(),
                    moneda: "VES".to_string(),
                    umbral: "0.8".to_string(),
                    desde_mes: "2026-11".to_string(),
                }),
            })
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec!["q-1".to_string()]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let mut caso = QuitarPresupuesto::nuevo(&mut almacen, &reloj, &ids, &dispositivo);

        assert!(caso.ejecutar("cat-alimentacion").unwrap());

        // Repetir la acción no crea otro evento.
        assert!(!caso.ejecutar("cat-alimentacion").unwrap());

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 2);

        let noviembre = proyectar_presupuestos(&eventos, "2026-11");

        let diciembre = proyectar_presupuestos(&eventos, "2026-12");

        assert_eq!(noviembre["cat-alimentacion"].limite, "60000.00");
        assert!(!diciembre.contains_key("cat-alimentacion"));
    }
}
