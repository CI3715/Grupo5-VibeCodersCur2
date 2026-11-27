//! Implementación real del puerto [`AlmacenSincronizacionLibro`]
//! (crate `aplicacion`) sobre las tablas `sync_libro_*` de
//! [`crate::sqlite_eventos`] (Entrega 8).
//!
//! Solo delega: toda la lógica de SQL vive en los métodos inherentes de
//! [`AlmacenEventosSqlite`] agregados junto con la migración a la versión 4
//! del esquema.

use aplicacion::puertos::{AlmacenSincronizacionLibro, DestinoLibro};

use crate::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen};

impl AlmacenSincronizacionLibro for AlmacenEventosSqlite {
    type Error = ErrorAlmacen;

    fn lotes_ya_leidos(&self) -> Result<Vec<String>, Self::Error> {
        AlmacenEventosSqlite::lotes_ya_leidos(self)
    }

    fn lote_ya_leido(&self, lote_id: &str) -> Result<bool, Self::Error> {
        AlmacenEventosSqlite::lote_ya_leido(self, lote_id)
    }

    fn marcar_lote_leido(&mut self, lote_id: &str, leido_en: &str) -> Result<(), Self::Error> {
        AlmacenEventosSqlite::marcar_lote_leido(self, lote_id, leido_en)
    }

    fn eventos_ya_enviados(&self) -> Result<Vec<String>, Self::Error> {
        AlmacenEventosSqlite::eventos_ya_enviados(self)
    }

    fn marcar_eventos_enviados(
        &mut self,
        ids: &[String],
        enviado_en: &str,
    ) -> Result<(), Self::Error> {
        AlmacenEventosSqlite::marcar_eventos_enviados(self, ids, enviado_en)
    }

    fn destino(&self) -> Result<Option<DestinoLibro>, Self::Error> {
        AlmacenEventosSqlite::destino_libro(self)
    }

    fn configurar_destino(&mut self, destino: DestinoLibro) -> Result<(), Self::Error> {
        AlmacenEventosSqlite::configurar_destino_libro(self, &destino)
    }

    fn ultima_sincronizacion(&self) -> Result<Option<String>, Self::Error> {
        AlmacenEventosSqlite::ultima_sincronizacion_libro(self)
    }

    fn marcar_sincronizado(&mut self, momento: &str) -> Result<(), Self::Error> {
        AlmacenEventosSqlite::marcar_sincronizado_libro(self, momento)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use aplicacion::puertos::TipoDestinoLibro;

    #[test]
    fn lote_no_leido_por_defecto_y_se_marca_como_leido() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        assert!(!almacen.lote_ya_leido("lote-1").expect("no se pudo leer"));

        AlmacenSincronizacionLibro::marcar_lote_leido(
            &mut almacen,
            "lote-1",
            "2026-11-24T10:00:00Z",
        )
        .expect("no se pudo marcar el lote");

        assert!(almacen.lote_ya_leido("lote-1").expect("no se pudo leer"));
    }

    #[test]
    fn marcar_el_mismo_lote_leido_dos_veces_no_falla() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        for _ in 0..2 {
            AlmacenSincronizacionLibro::marcar_lote_leido(
                &mut almacen,
                "lote-1",
                "2026-11-24T10:00:00Z",
            )
            .expect("no se pudo marcar el lote");
        }

        assert!(almacen.lote_ya_leido("lote-1").expect("no se pudo leer"));
    }

    #[test]
    fn eventos_enviados_empieza_vacio_y_se_puede_marcar() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        assert!(
            almacen
                .eventos_ya_enviados()
                .expect("no se pudo leer")
                .is_empty()
        );

        almacen
            .marcar_eventos_enviados(
                &["ev-1".to_string(), "ev-2".to_string()],
                "2026-11-24T10:00:00Z",
            )
            .expect("no se pudo marcar");

        let mut enviados = almacen.eventos_ya_enviados().expect("no se pudo leer");
        enviados.sort();
        assert_eq!(enviados, vec!["ev-1".to_string(), "ev-2".to_string()]);
    }

    #[test]
    fn marcar_el_mismo_evento_enviado_dos_veces_no_duplica() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .marcar_eventos_enviados(&["ev-1".to_string()], "2026-11-24T10:00:00Z")
            .expect("no se pudo marcar la primera vez");
        almacen
            .marcar_eventos_enviados(&["ev-1".to_string()], "2026-11-24T10:05:00Z")
            .expect("no se pudo marcar la segunda vez");

        assert_eq!(
            almacen
                .eventos_ya_enviados()
                .expect("no se pudo leer")
                .len(),
            1
        );
    }

    #[test]
    fn destino_es_none_hasta_que_se_configura() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        assert_eq!(almacen.destino_libro().expect("no se pudo leer"), None);

        let destino = DestinoLibro {
            tipo: TipoDestinoLibro::Carpeta,
            destino: "/ruta/compartida".to_string(),
        };
        almacen
            .configurar_destino_libro(&destino)
            .expect("no se pudo configurar");

        assert_eq!(
            almacen.destino_libro().expect("no se pudo leer"),
            Some(destino)
        );
    }

    #[test]
    fn configurar_destino_reemplaza_el_anterior() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .configurar_destino_libro(&DestinoLibro {
                tipo: TipoDestinoLibro::Carpeta,
                destino: "/ruta/vieja".to_string(),
            })
            .expect("no se pudo configurar la primera vez");
        almacen
            .configurar_destino_libro(&DestinoLibro {
                tipo: TipoDestinoLibro::Git,
                destino: "git@ejemplo:repo.git".to_string(),
            })
            .expect("no se pudo configurar la segunda vez");

        assert_eq!(
            almacen.destino_libro().expect("no se pudo leer"),
            Some(DestinoLibro {
                tipo: TipoDestinoLibro::Git,
                destino: "git@ejemplo:repo.git".to_string(),
            })
        );
    }

    #[test]
    fn ultima_sincronizacion_es_none_hasta_que_se_marca() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        assert_eq!(
            almacen
                .ultima_sincronizacion_libro()
                .expect("no se pudo leer"),
            None
        );

        almacen
            .marcar_sincronizado_libro("2026-11-24T10:00:00Z")
            .expect("no se pudo marcar");

        assert_eq!(
            almacen
                .ultima_sincronizacion_libro()
                .expect("no se pudo leer"),
            Some("2026-11-24T10:00:00Z".to_string())
        );
    }

    #[test]
    fn devuelve_los_lotes_ya_leidos() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        AlmacenSincronizacionLibro::marcar_lote_leido(
            &mut almacen,
            "lote-002",
            "2026-11-27T00:00:00Z",
        )
        .expect("no se pudo marcar el primer lote");

        AlmacenSincronizacionLibro::marcar_lote_leido(
            &mut almacen,
            "lote-001",
            "2026-11-27T00:01:00Z",
        )
        .expect("no se pudo marcar el segundo lote");

        assert_eq!(
            AlmacenSincronizacionLibro::lotes_ya_leidos(&almacen)
                .expect("no se pudieron consultar los lotes"),
            vec!["lote-001".to_string(), "lote-002".to_string(),]
        );
    }
}
