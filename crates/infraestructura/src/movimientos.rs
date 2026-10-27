//! Guardar y leer los eventos de Entrega 3 (`CategoriaCreada`,
//! `MovimientoRegistrado`, `MovimientoCorregido`) sobre el almacén genérico
//! de [`crate::sqlite_eventos`], y la carga de las categorías de fábrica
//! (la lista es la de `aplicacion`).
//!
//! Igual que en [`crate::cuentas`]: esto solo convierte eventos de dominio
//! a/desde el formato genérico (JSON en `datos`); no implementa ningún
//! puerto de `aplicacion` todavía porque sus casos de uso de Entrega 3 no
//! existen aún.

pub use aplicacion::casos_uso::categorias_de_fabrica;
use dominio::libro::{CategoriaCreada, MovimientoCorregido, MovimientoRegistrado};

use crate::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen, EventoAlmacenado};

impl AlmacenEventosSqlite {
    /// Guarda un evento `CategoriaCreada`. No pertenece a ninguna cuenta en
    /// particular, así que no llena la columna `cuenta_id`.
    pub fn insertar_categoria_creada(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &CategoriaCreada,
    ) -> Result<bool, ErrorAlmacen> {
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: CategoriaCreada::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: None,
        })
    }

    /// Lista todas las categorías guardadas, en orden de inserción.
    pub fn listar_categorias_creadas(&self) -> Result<Vec<CategoriaCreada>, ErrorAlmacen> {
        self.listar_por_tipo(CategoriaCreada::TIPO)?
            .into_iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    /// Guarda un evento `MovimientoRegistrado`, con `cuenta_id` en la
    /// columna dedicada para poder listarlo por cuenta.
    pub fn insertar_movimiento_registrado(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &MovimientoRegistrado,
    ) -> Result<bool, ErrorAlmacen> {
        let cuenta_id = evento.cuenta_id.clone();
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: MovimientoRegistrado::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: Some(cuenta_id),
        })
    }

    /// Lista los movimientos registrados de una cuenta (sin incluir sus
    /// ajustes, que son eventos `MovimientoCorregido` aparte), en orden de
    /// inserción. Usa el índice por `cuenta_id` de la versión 2 del esquema.
    pub fn listar_movimientos_registrados_por_cuenta(
        &self,
        cuenta_id: &str,
    ) -> Result<Vec<MovimientoRegistrado>, ErrorAlmacen> {
        self.listar_por_cuenta(cuenta_id)?
            .into_iter()
            .filter(|evento| evento.tipo == MovimientoRegistrado::TIPO)
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    /// Guarda un evento `MovimientoCorregido` (un ajuste), con `cuenta_id`
    /// en la columna dedicada: a diferencia de Entrega 2, el evento ya trae
    /// su propio `cuenta_id`.
    pub fn insertar_movimiento_corregido(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &MovimientoCorregido,
    ) -> Result<bool, ErrorAlmacen> {
        let cuenta_id = evento.cuenta_id.clone();
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: MovimientoCorregido::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: Some(cuenta_id),
        })
    }

    /// Lista todos los ajustes guardados, en orden de inserción.
    pub fn listar_movimientos_corregidos(&self) -> Result<Vec<MovimientoCorregido>, ErrorAlmacen> {
        self.listar_por_tipo(MovimientoCorregido::TIPO)?
            .into_iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    /// Lista los ajustes de una cuenta, en orden de inserción. Usa el
    /// índice por `cuenta_id` de la versión 2 del esquema.
    pub fn listar_movimientos_corregidos_por_cuenta(
        &self,
        cuenta_id: &str,
    ) -> Result<Vec<MovimientoCorregido>, ErrorAlmacen> {
        self.listar_por_cuenta(cuenta_id)?
            .into_iter()
            .filter(|evento| evento.tipo == MovimientoCorregido::TIPO)
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    /// Movimientos registrados de una cuenta con fecha menor o igual a
    /// `hasta` ("AAAA-MM-DD"), para reconstruir el patrimonio en una fecha
    /// pasada. La comparación es de texto ISO, igual que en el dominio
    /// (funciona porque el formato es de ancho fijo).
    pub fn listar_movimientos_registrados_por_cuenta_hasta(
        &self,
        cuenta_id: &str,
        hasta: &str,
    ) -> Result<Vec<MovimientoRegistrado>, ErrorAlmacen> {
        Ok(self
            .listar_movimientos_registrados_por_cuenta(cuenta_id)?
            .into_iter()
            .filter(|evento| evento.fecha.as_str() <= hasta)
            .collect())
    }

    /// Ajustes de una cuenta con fecha menor o igual a `hasta`
    /// ("AAAA-MM-DD"), para el mismo patrimonio histórico.
    pub fn listar_movimientos_corregidos_por_cuenta_hasta(
        &self,
        cuenta_id: &str,
        hasta: &str,
    ) -> Result<Vec<MovimientoCorregido>, ErrorAlmacen> {
        Ok(self
            .listar_movimientos_corregidos_por_cuenta(cuenta_id)?
            .into_iter()
            .filter(|evento| evento.fecha.as_str() <= hasta)
            .collect())
    }
}

/// Inserta las categorías de fábrica que todavía no existan. Llamarlo en
/// cada arranque de la app es seguro: los ids fijos de
/// [`categorias_de_fabrica`] hacen que no se dupliquen. La lista es la de
/// `aplicacion` (no hay otra copia), y los casos de uso tampoco las repiten
/// si ya están guardadas como eventos.
pub fn cargar_categorias_de_fabrica(
    almacen: &AlmacenEventosSqlite,
    registrado_en: &str,
    dispositivo: &str,
) -> Result<(), ErrorAlmacen> {
    for categoria in categorias_de_fabrica() {
        almacen.insertar_categoria_creada(
            categoria.id().valor(),
            registrado_en,
            dispositivo,
            &categoria.evento_creacion(),
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominio::libro::TipoMovimiento;

    fn movimiento_de_prueba(id: &str, cuenta_id: &str) -> MovimientoRegistrado {
        MovimientoRegistrado {
            movimiento_id: id.to_string(),
            cuenta_id: cuenta_id.to_string(),
            categoria_id: "cat-comida".to_string(),
            tipo: TipoMovimiento::Gasto,
            monto: "50.00".to_string(),
            fecha: "2026-10-22".to_string(),
            nota: None,
        }
    }

    fn correccion_de_prueba(
        ajuste_id: &str,
        movimiento_id: &str,
        cuenta_id: &str,
    ) -> MovimientoCorregido {
        MovimientoCorregido {
            ajuste_id: ajuste_id.to_string(),
            cuenta_id: cuenta_id.to_string(),
            movimiento_id: movimiento_id.to_string(),
            monto_correcto: "40.00".to_string(),
            diferencia: "10.00".to_string(),
            fecha: "2026-10-22".to_string(),
        }
    }

    #[test]
    fn insertar_y_listar_categoria_creada() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = CategoriaCreada {
            categoria_id: "cat-1".to_string(),
            nombre: "Sueldo".to_string(),
            tipo: TipoMovimiento::Ingreso,
        };

        let era_nuevo = almacen
            .insertar_categoria_creada("e-1", "2026-10-22T00:00:00Z", "dispositivo-prueba", &evento)
            .expect("no se pudo insertar");
        assert!(era_nuevo);

        let categorias = almacen
            .listar_categorias_creadas()
            .expect("no se pudo listar");
        assert_eq!(categorias, vec![evento]);
    }

    #[test]
    fn insertar_movimiento_dos_veces_es_idempotente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = movimiento_de_prueba("mov-1", "c-1");

        assert!(
            almacen
                .insertar_movimiento_registrado(
                    "e-1",
                    "2026-10-22T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("primera inserción falló")
        );
        assert!(
            !almacen
                .insertar_movimiento_registrado(
                    "e-1",
                    "2026-10-22T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("segunda inserción falló")
        );
    }

    #[test]
    fn lista_movimientos_registrados_de_una_cuenta() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let de_c1 = movimiento_de_prueba("mov-1", "c-1");
        let otro_de_c1 = movimiento_de_prueba("mov-2", "c-1");
        let de_c2 = movimiento_de_prueba("mov-3", "c-2");

        for evento in [&de_c1, &otro_de_c1, &de_c2] {
            almacen
                .insertar_movimiento_registrado(
                    &evento.movimiento_id,
                    "2026-10-22T00:00:00Z",
                    "dispositivo-prueba",
                    evento,
                )
                .expect("no se pudo insertar");
        }

        let resultado = almacen
            .listar_movimientos_registrados_por_cuenta("c-1")
            .expect("no se pudo listar");

        assert_eq!(resultado, vec![de_c1, otro_de_c1]);
    }

    #[test]
    fn insertar_y_listar_movimiento_corregido() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = correccion_de_prueba("ajuste-1", "mov-1", "c-1");

        almacen
            .insertar_movimiento_corregido(
                "e-1",
                "2026-10-22T00:00:00Z",
                "dispositivo-prueba",
                &evento,
            )
            .expect("no se pudo insertar");

        let corregidos = almacen
            .listar_movimientos_corregidos()
            .expect("no se pudo listar");
        assert_eq!(corregidos, vec![evento]);
    }

    #[test]
    fn lista_movimientos_corregidos_de_una_cuenta() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let de_c1 = correccion_de_prueba("ajuste-1", "mov-1", "c-1");
        let de_c2 = correccion_de_prueba("ajuste-2", "mov-2", "c-2");

        for evento in [&de_c1, &de_c2] {
            almacen
                .insertar_movimiento_corregido(
                    &evento.ajuste_id,
                    "2026-10-22T00:00:00Z",
                    "dispositivo-prueba",
                    evento,
                )
                .expect("no se pudo insertar");
        }

        let resultado = almacen
            .listar_movimientos_corregidos_por_cuenta("c-1")
            .expect("no se pudo listar");

        assert_eq!(resultado, vec![de_c1]);
    }

    #[test]
    fn lista_movimientos_registrados_por_cuenta_hasta_una_fecha() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let mut antes = movimiento_de_prueba("mov-1", "c-1");
        antes.fecha = "2026-10-10".to_string();
        let mut en_la_fecha = movimiento_de_prueba("mov-2", "c-1");
        en_la_fecha.fecha = "2026-10-15".to_string();
        let mut despues = movimiento_de_prueba("mov-3", "c-1");
        despues.fecha = "2026-10-20".to_string();

        for evento in [&antes, &en_la_fecha, &despues] {
            almacen
                .insertar_movimiento_registrado(
                    &evento.movimiento_id,
                    "2026-10-22T00:00:00Z",
                    "dispositivo-prueba",
                    evento,
                )
                .expect("no se pudo insertar");
        }

        let resultado = almacen
            .listar_movimientos_registrados_por_cuenta_hasta("c-1", "2026-10-15")
            .expect("no se pudo listar");

        assert_eq!(resultado, vec![antes, en_la_fecha]);
    }

    #[test]
    fn lista_movimientos_corregidos_por_cuenta_hasta_una_fecha() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let mut antes = correccion_de_prueba("ajuste-1", "mov-1", "c-1");
        antes.fecha = "2026-10-10".to_string();
        let mut despues = correccion_de_prueba("ajuste-2", "mov-2", "c-1");
        despues.fecha = "2026-10-20".to_string();

        for evento in [&antes, &despues] {
            almacen
                .insertar_movimiento_corregido(
                    &evento.ajuste_id,
                    "2026-10-22T00:00:00Z",
                    "dispositivo-prueba",
                    evento,
                )
                .expect("no se pudo insertar");
        }

        let resultado = almacen
            .listar_movimientos_corregidos_por_cuenta_hasta("c-1", "2026-10-15")
            .expect("no se pudo listar");

        assert_eq!(resultado, vec![antes]);
    }

    #[test]
    fn cargar_categorias_de_fabrica_las_inserta_todas() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        cargar_categorias_de_fabrica(&almacen, "2026-10-22T00:00:00Z", "dispositivo-prueba")
            .expect("no se pudo cargar");

        let categorias = almacen
            .listar_categorias_creadas()
            .expect("no se pudo listar");
        assert_eq!(categorias.len(), categorias_de_fabrica().len());
    }

    #[test]
    fn cargar_categorias_de_fabrica_dos_veces_no_las_duplica() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        cargar_categorias_de_fabrica(&almacen, "2026-10-22T00:00:00Z", "dispositivo-prueba")
            .expect("primera carga falló");
        cargar_categorias_de_fabrica(&almacen, "2026-10-22T00:00:00Z", "dispositivo-prueba")
            .expect("segunda carga falló");

        let categorias = almacen
            .listar_categorias_creadas()
            .expect("no se pudo listar");
        assert_eq!(categorias.len(), categorias_de_fabrica().len());
    }

    #[test]
    fn las_categorias_de_fabrica_tienen_ids_fijos_y_unicos() {
        let ids: Vec<String> = categorias_de_fabrica()
            .iter()
            .map(|c| c.id().valor().to_string())
            .collect();
        let mut ids_unicos = ids.clone();
        ids_unicos.sort();
        ids_unicos.dedup();

        assert_eq!(ids.len(), ids_unicos.len());
    }
}
