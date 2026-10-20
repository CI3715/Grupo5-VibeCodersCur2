//! Almacén de eventos genérico sobre SQLite embebido (sin red, 100% local).
//!
//! Este módulo sigue sin conocer tipos de dominio concretos (`Cuenta`,
//! `Moneda`, etc.): solo sabe la forma genérica de un evento (id, tipo,
//! fecha, dispositivo, datos como JSON en texto). La conversión hacia y
//! desde eventos reales del dominio (como `CuentaCreada`) vive en
//! [`crate::cuentas`]. Falta todavía implementar el trait de repositorio
//! del crate `aplicacion` sobre este almacén.
//!
//! Los eventos son inmutables: no hay forma de actualizarlos ni borrarlos,
//! ni desde esta API ni directamente en SQLite (los triggers del esquema
//! rechazan cualquier UPDATE/DELETE sobre la tabla `eventos`).

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, params};
use thiserror::Error;

const NOMBRE_ARCHIVO_BD: &str = "cuentas-claras.db";

const ESQUEMA_SQL: &str = "
    PRAGMA user_version = 1;

    CREATE TABLE IF NOT EXISTS eventos (
        secuencia      INTEGER PRIMARY KEY AUTOINCREMENT,
        id             TEXT NOT NULL UNIQUE,
        tipo           TEXT NOT NULL,
        registrado_en  TEXT NOT NULL,
        dispositivo    TEXT NOT NULL,
        datos          TEXT NOT NULL
    );

    CREATE TRIGGER IF NOT EXISTS eventos_sin_update
    BEFORE UPDATE ON eventos
    BEGIN
        SELECT RAISE(ABORT, 'los eventos son inmutables: UPDATE no permitido');
    END;

    CREATE TRIGGER IF NOT EXISTS eventos_sin_delete
    BEFORE DELETE ON eventos
    BEGIN
        SELECT RAISE(ABORT, 'los eventos son inmutables: DELETE no permitido');
    END;
";

/// Errores posibles al usar el almacén de eventos. Los mensajes están en
/// español porque hoy se propagan sin traducir hacia el comando Tauri.
#[derive(Debug, Error)]
pub enum ErrorAlmacen {
    #[error("no se pudo abrir la base de datos: {0}")]
    Apertura(#[source] rusqlite::Error),

    #[error("no se pudo preparar el esquema de la base de datos: {0}")]
    Esquema(#[source] rusqlite::Error),

    #[error("no se pudo insertar el evento: {0}")]
    Insercion(#[source] rusqlite::Error),

    #[error("no se pudo leer los eventos: {0}")]
    Lectura(#[source] rusqlite::Error),

    #[error("no se pudo crear el directorio de datos en {ruta}: {origen}")]
    DirectorioDatos {
        ruta: String,
        #[source]
        origen: std::io::Error,
    },

    #[error("el evento no tiene el formato esperado: {0}")]
    FormatoEvento(#[source] serde_json::Error),
}

/// Un evento ya guardado, tal como se lee de la base de datos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventoAlmacenado {
    pub id: String,
    pub tipo: String,
    pub registrado_en: String,
    pub dispositivo: String,
    pub datos: String,
}

/// Almacén de eventos sobre un archivo SQLite (o en memoria, para pruebas).
pub struct AlmacenEventosSqlite {
    conexion: Connection,
}

impl AlmacenEventosSqlite {
    /// Abre (o crea) la base de datos en `ruta`. Se puede llamar varias
    /// veces sobre el mismo archivo sin error y sin duplicar el esquema.
    pub fn abrir(ruta: &Path) -> Result<Self, ErrorAlmacen> {
        let conexion = Connection::open(ruta).map_err(ErrorAlmacen::Apertura)?;
        Self::inicializar(conexion)
    }

    /// Abre una base de datos en memoria. Pensado para pruebas.
    pub fn en_memoria() -> Result<Self, ErrorAlmacen> {
        let conexion = Connection::open_in_memory().map_err(ErrorAlmacen::Apertura)?;
        Self::inicializar(conexion)
    }

    fn inicializar(conexion: Connection) -> Result<Self, ErrorAlmacen> {
        conexion
            .execute_batch(ESQUEMA_SQL)
            .map_err(ErrorAlmacen::Esquema)?;

        Ok(Self { conexion })
    }

    /// Inserta un evento. Devuelve `true` si era nuevo y `false` si ya
    /// existía un evento con el mismo `id` (idempotente: nunca falla ni
    /// duplica por insertar dos veces el mismo id).
    pub fn insertar(&self, evento: &EventoAlmacenado) -> Result<bool, ErrorAlmacen> {
        let filas_afectadas = self
            .conexion
            .execute(
                "INSERT OR IGNORE INTO eventos (id, tipo, registrado_en, dispositivo, datos)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    evento.id,
                    evento.tipo,
                    evento.registrado_en,
                    evento.dispositivo,
                    evento.datos
                ],
            )
            .map_err(ErrorAlmacen::Insercion)?;

        Ok(filas_afectadas > 0)
    }

    /// Lista todos los eventos en el orden en que se insertaron.
    pub fn listar(&self) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos
                 FROM eventos
                 ORDER BY secuencia ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map([], Self::fila_a_evento)
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Lista los eventos de un `tipo` dado, en orden de inserción.
    pub fn listar_por_tipo(&self, tipo: &str) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos
                 FROM eventos
                 WHERE tipo = ?1
                 ORDER BY secuencia ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map(params![tipo], Self::fila_a_evento)
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    fn fila_a_evento(fila: &rusqlite::Row<'_>) -> rusqlite::Result<EventoAlmacenado> {
        Ok(EventoAlmacenado {
            id: fila.get(0)?,
            tipo: fila.get(1)?,
            registrado_en: fila.get(2)?,
            dispositivo: fila.get(3)?,
            datos: fila.get(4)?,
        })
    }
}

/// Dado un directorio de datos, devuelve la ruta del archivo
/// `cuentas-claras.db`, creando el directorio si no existe.
///
/// Nota: por ahora no se conecta al `app_data_dir` de Tauri; eso se hará al
/// integrar este módulo en la raíz de composición de la app.
pub fn ruta_base_datos(directorio_datos: &Path) -> Result<PathBuf, ErrorAlmacen> {
    fs::create_dir_all(directorio_datos).map_err(|origen| ErrorAlmacen::DirectorioDatos {
        ruta: directorio_datos.display().to_string(),
        origen,
    })?;

    Ok(directorio_datos.join(NOMBRE_ARCHIVO_BD))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn evento_de_prueba(id: &str, tipo: &str) -> EventoAlmacenado {
        EventoAlmacenado {
            id: id.to_string(),
            tipo: tipo.to_string(),
            registrado_en: "2026-01-01T00:00:00Z".to_string(),
            dispositivo: "dispositivo-prueba".to_string(),
            datos: r#"{"clave":"valor"}"#.to_string(),
        }
    }

    #[test]
    fn abrir_dos_veces_no_falla_ni_duplica_tabla() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("eventos.db");

        let primero = AlmacenEventosSqlite::abrir(&ruta).expect("primera apertura falló");
        primero
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");
        drop(primero);

        let segundo = AlmacenEventosSqlite::abrir(&ruta).expect("segunda apertura falló");
        let eventos = segundo.listar().expect("no se pudo listar");

        assert_eq!(eventos.len(), 1);
    }

    #[test]
    fn insertar_y_leer_devuelve_los_mismos_datos() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = evento_de_prueba("1", "CuentaCreada");

        let era_nuevo = almacen.insertar(&evento).expect("no se pudo insertar");
        assert!(era_nuevo);

        let eventos = almacen.listar().expect("no se pudo listar");
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0], evento);
    }

    #[test]
    fn insertar_el_mismo_id_dos_veces_es_idempotente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = evento_de_prueba("1", "CuentaCreada");

        assert!(almacen.insertar(&evento).expect("primera inserción falló"));
        assert!(!almacen.insertar(&evento).expect("segunda inserción falló"));

        let eventos = almacen.listar().expect("no se pudo listar");
        assert_eq!(eventos.len(), 1);
    }

    #[test]
    fn listar_respeta_el_orden_de_insercion() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar el primero");
        almacen
            .insertar(&evento_de_prueba("2", "CuentaCreada"))
            .expect("no se pudo insertar el segundo");
        almacen
            .insertar(&evento_de_prueba("3", "CuentaCreada"))
            .expect("no se pudo insertar el tercero");

        let eventos = almacen.listar().expect("no se pudo listar");
        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();

        assert_eq!(ids, vec!["1", "2", "3"]);
    }

    #[test]
    fn listar_por_tipo_filtra_correctamente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");
        almacen
            .insertar(&evento_de_prueba("2", "CuentaRenombrada"))
            .expect("no se pudo insertar");
        almacen
            .insertar(&evento_de_prueba("3", "CuentaCreada"))
            .expect("no se pudo insertar");

        let eventos = almacen
            .listar_por_tipo("CuentaCreada")
            .expect("no se pudo listar por tipo");
        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();

        assert_eq!(ids, vec!["1", "3"]);
    }

    #[test]
    fn los_eventos_persisten_tras_cerrar_y_reabrir() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("eventos.db");
        let evento = evento_de_prueba("1", "CuentaCreada");

        {
            let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir");
            almacen.insertar(&evento).expect("no se pudo insertar");
        } // se cierra (drop) al salir del bloque

        let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo reabrir");
        let eventos = almacen.listar().expect("no se pudo listar");

        assert_eq!(eventos, vec![evento]);
    }

    #[test]
    fn update_directo_es_rechazado_por_el_trigger() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        almacen
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");

        let resultado = almacen
            .conexion
            .execute("UPDATE eventos SET tipo = 'Modificado' WHERE id = '1'", []);

        assert!(resultado.is_err());

        let eventos = almacen.listar().expect("no se pudo listar");
        assert_eq!(eventos[0].tipo, "CuentaCreada");
    }

    #[test]
    fn delete_directo_es_rechazado_por_el_trigger() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        almacen
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");

        let resultado = almacen
            .conexion
            .execute("DELETE FROM eventos WHERE id = '1'", []);

        assert!(resultado.is_err());

        let eventos = almacen.listar().expect("no se pudo listar");
        assert_eq!(eventos.len(), 1);
    }

    #[test]
    fn ruta_base_datos_crea_el_directorio_si_no_existe() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let subdirectorio = directorio.path().join("datos").join("cuentas-claras");

        let ruta = ruta_base_datos(&subdirectorio).expect("no se pudo calcular la ruta");

        assert!(subdirectorio.is_dir());
        assert_eq!(ruta, subdirectorio.join("cuentas-claras.db"));
    }
}
