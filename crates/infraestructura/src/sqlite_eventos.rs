//! Almacén de eventos genérico sobre SQLite embebido (sin red, 100% local).
//!
//! Este módulo sigue sin conocer tipos de dominio concretos (`Cuenta`,
//! `Moneda`, etc.): solo sabe la forma genérica de un evento (id, tipo,
//! fecha, dispositivo, datos como JSON en texto, y desde la versión 2 del
//! esquema, el id de la cuenta a la que pertenece; desde la versión 3,
//! además `origen_id` para los eventos que vienen de un cambio del
//! servidor). La conversión hacia y desde eventos reales del dominio vive
//! en [`crate::cuentas`] y [`crate::movimientos`], que también implementan
//! ahí el trait `AlmacenEventos` de `aplicacion` sobre este almacén.
//!
//! Los eventos son inmutables: no hay forma de actualizarlos ni borrarlos,
//! ni desde esta API ni directamente en SQLite (los triggers del esquema
//! rechazan cualquier UPDATE/DELETE sobre la tabla `eventos`). La migración
//! de esquema es la única excepción: reconstruye la tabla internamente para
//! agregar columnas (`cuenta_id` en [`migrar_a_v2`], `origen_id` en
//! [`migrar_a_v3`]), pero conserva todas las filas tal cual estaban.
//!
//! Desde la versión 3 (Entrega 7) el esquema también tiene las tablas de
//! sincronización con el servidor: `estado_sincronizacion` (cursor y fecha
//! de la última sincronización exitosa), `pendientes_de_aplicar` (partes
//! de gasto de grupo sin cuenta elegida todavía), `cuenta_por_grupo` y
//! `cola_gastos` — ver [`migrar_a_v3`] y [`AlmacenEventosSqlite::aplicar_lote`].

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use aplicacion::puertos::{
    CuentaDeGrupo, DestinoLibro, EventoRechazado, InformeImportacion, TipoDestinoLibro,
};
use thiserror::Error;

const NOMBRE_ARCHIVO_BD: &str = "cuentas-claras.db";
const VERSION_ESQUEMA: i64 = 4;

const ESQUEMA_V1_SQL: &str = "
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
    /// Id de la cuenta a la que pertenece el evento, si aplica (columna
    /// agregada en la versión 2 del esquema, con índice). `None` para
    /// eventos que no están atados a ninguna cuenta en particular.
    pub cuenta_id: Option<String>,
    /// Id del cambio del servidor que originó este evento (columna
    /// agregada en la versión 3, con índice único — INV-13/INV-15). `None`
    /// para eventos que no vienen de una sincronización.
    pub origen_id: Option<String>,
}

/// Una parte de gasto de grupo que todavía no se pudo convertir en evento
/// porque su grupo no tiene cuenta elegida (ver `cuenta_por_grupo`).
/// Entrega 7 — ver [`AlmacenEventosSqlite::aplicar_lote`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendienteAlmacenada {
    pub origen_id: String,
    pub grupo_id: String,
    pub datos: String,
    pub llegada: String,
}

/// Almacén de eventos sobre un archivo SQLite (o en memoria, para pruebas).
pub struct AlmacenEventosSqlite {
    conexion: Connection,
}

impl AlmacenEventosSqlite {
    /// Abre (o crea) la base de datos en `ruta`. Se puede llamar varias
    /// veces sobre el mismo archivo sin error y sin duplicar el esquema ni
    /// perder los eventos ya guardados (incluidos los de versiones
    /// anteriores del esquema: ver [`migrar_a_v2`]).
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
            .execute_batch(ESQUEMA_V1_SQL)
            .map_err(ErrorAlmacen::Esquema)?;

        migrar_a_v2(&conexion)?;
        migrar_a_v3(&conexion)?;
        migrar_a_v4(&conexion)?;

        Ok(Self { conexion })
    }

    /// Inserta un evento. Devuelve `true` si era nuevo y `false` si ya
    /// existía un evento con el mismo `id` (idempotente: nunca falla ni
    /// duplica por insertar dos veces el mismo id — INV-13).
    pub fn insertar(&self, evento: &EventoAlmacenado) -> Result<bool, ErrorAlmacen> {
        let filas_afectadas = self
            .conexion
            .execute(
                "INSERT OR IGNORE INTO eventos (id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    evento.id,
                    evento.tipo,
                    evento.registrado_en,
                    evento.dispositivo,
                    evento.datos,
                    evento.cuenta_id,
                    evento.origen_id,
                ],
            )
            .map_err(ErrorAlmacen::Insercion)?;

        Ok(filas_afectadas > 0)
    }

    /// Lista todos los eventos en orden determinista: momento de registro,
    /// luego dispositivo de origen, luego id (Entrega 8). `secuencia` (el
    /// orden de inserción local) ya no sirve como orden de lectura: cada
    /// dispositivo tiene su propia numeración, así que dos dispositivos con
    /// los mismos eventos deben obtener siempre el mismo orden sin importar
    /// cómo ni cuándo los recibieron. El índice `idx_eventos_orden`
    /// (ver `migrar_a_v4`) existe para que este `ORDER BY` sea rápido.
    pub fn listar(&self) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 ORDER BY registrado_en ASC, dispositivo ASC, id ASC",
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
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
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

    /// Lista los eventos de una cuenta dada (cualquier tipo), en orden de
    /// inserción. Usa el índice agregado en la versión 2 del esquema.
    pub fn listar_por_cuenta(
        &self,
        cuenta_id: &str,
    ) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 WHERE cuenta_id = ?1
                 ORDER BY secuencia ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map(params![cuenta_id], Self::fila_a_evento)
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
            cuenta_id: fila.get(5)?,
            origen_id: fila.get(6)?,
        })
    }

    /// Entrega 7 — cursor de sincronización actual (0 si nunca se
    /// sincronizó).
    pub fn cursor(&self) -> Result<i64, ErrorAlmacen> {
        self.conexion
            .query_row(
                "SELECT cursor FROM estado_sincronizacion WHERE id = 1",
                [],
                |fila| fila.get(0),
            )
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Entrega 7 — pendientes de aplicar, en el orden en que llegaron.
    pub fn listar_pendientes(&self) -> Result<Vec<PendienteAlmacenada>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT origen_id, grupo_id, datos, llegada
                 FROM pendientes_de_aplicar
                 ORDER BY llegada ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map([], |fila| {
                Ok(PendienteAlmacenada {
                    origen_id: fila.get(0)?,
                    grupo_id: fila.get(1)?,
                    datos: fila.get(2)?,
                    llegada: fila.get(3)?,
                })
            })
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Cuenta personal elegida para aplicar partes del grupo.
    pub fn cuenta_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, ErrorAlmacen> {
        self.conexion
            .query_row(
                "SELECT cuenta_id FROM cuenta_por_grupo WHERE grupo_id = ?1",
                params![grupo_id],
                |fila| fila.get(0),
            )
            .optional()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Entrega 7 — aplica un lote de cambios de grupo en una sola
    /// transacción: inserta los eventos nuevos (idempotente por `id`,
    /// igual que [`Self::insertar`] — INV-13), guarda los pendientes
    /// nuevos, borra de "pendientes" los que este lote resuelve, y deja
    /// el cursor y la fecha de sincronización en `estado_sincronizacion`.
    /// Si cualquier paso falla, no se guarda nada de todo esto, ni el
    /// cursor avanza.
    pub fn aplicar_lote(
        &mut self,
        eventos: &[EventoAlmacenado],
        pendientes_nuevos: &[PendienteAlmacenada],
        ids_pendientes_resueltos: &[String],
        cuentas_por_grupo_actualizadas: &[CuentaDeGrupo],
        nuevo_cursor: i64,
        sincronizado_en: Option<&str>,
    ) -> Result<(), ErrorAlmacen> {
        let tx = self
            .conexion
            .transaction()
            .map_err(ErrorAlmacen::Insercion)?;

        for evento in eventos {
            tx.execute(
                "INSERT OR IGNORE INTO eventos
                    (id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    evento.id,
                    evento.tipo,
                    evento.registrado_en,
                    evento.dispositivo,
                    evento.datos,
                    evento.cuenta_id,
                    evento.origen_id,
                ],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        }

        for pendiente in pendientes_nuevos {
            tx.execute(
                "INSERT OR IGNORE INTO pendientes_de_aplicar (origen_id, grupo_id, datos, llegada)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    pendiente.origen_id,
                    pendiente.grupo_id,
                    pendiente.datos,
                    pendiente.llegada,
                ],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        }

        for id in ids_pendientes_resueltos {
            tx.execute(
                "DELETE FROM pendientes_de_aplicar WHERE origen_id = ?1",
                params![id],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        }

        for cuenta in cuentas_por_grupo_actualizadas {
            tx.execute(
                "INSERT INTO cuenta_por_grupo (grupo_id, cuenta_id)
                 VALUES (?1, ?2)
                 ON CONFLICT(grupo_id) DO UPDATE SET cuenta_id = excluded.cuenta_id",
                params![cuenta.grupo_id, cuenta.cuenta_id],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        }

        tx.execute(
            "UPDATE estado_sincronizacion
             SET cursor = ?1, ultima_sincronizacion = COALESCE(?2, ultima_sincronizacion)
             WHERE id = 1",
            params![nuevo_cursor, sincronizado_en],
        )
        .map_err(ErrorAlmacen::Insercion)?;

        tx.commit().map_err(ErrorAlmacen::Insercion)?;

        Ok(())
    }

    /// Entrega 8 — importa un lote de eventos de otro dispositivo en una
    /// sola transacción. Por cada evento: si el id no existía, lo inserta
    /// (nuevo); si existía con el mismo tipo, momento, dispositivo y datos
    /// (comparando el JSON interpretado, no el texto: el orden de las
    /// claves puede variar entre dispositivos), lo reconoce sin duplicar
    /// (existente); si existía con otro contenido, lo rechaza sin afectar
    /// al resto del lote.
    pub fn importar(
        &mut self,
        eventos: &[EventoAlmacenado],
    ) -> Result<InformeImportacion, ErrorAlmacen> {
        let tx = self
            .conexion
            .transaction()
            .map_err(ErrorAlmacen::Insercion)?;
        let mut informe = InformeImportacion::default();

        for evento in eventos {
            let existente: Option<(String, String, String, String)> = tx
                .query_row(
                    "SELECT tipo, registrado_en, dispositivo, datos FROM eventos WHERE id = ?1",
                    params![evento.id],
                    |fila| Ok((fila.get(0)?, fila.get(1)?, fila.get(2)?, fila.get(3)?)),
                )
                .optional()
                .map_err(ErrorAlmacen::Lectura)?;

            match existente {
                None => {
                    tx.execute(
                        "INSERT INTO eventos
                            (id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            evento.id,
                            evento.tipo,
                            evento.registrado_en,
                            evento.dispositivo,
                            evento.datos,
                            evento.cuenta_id,
                            evento.origen_id,
                        ],
                    )
                    .map_err(ErrorAlmacen::Insercion)?;
                    informe.nuevos += 1;
                }
                Some((tipo, registrado_en, dispositivo, datos)) => {
                    let mismo_contenido = tipo == evento.tipo
                        && registrado_en == evento.registrado_en
                        && dispositivo == evento.dispositivo
                        && contenido_json_igual(&datos, &evento.datos);

                    if mismo_contenido {
                        informe.existentes += 1;
                    } else {
                        informe.rechazados.push(EventoRechazado {
                            id: evento.id.clone(),
                            motivo: "ya existe un evento con este id y otro contenido".to_string(),
                        });
                    }
                }
            }
        }

        tx.commit().map_err(ErrorAlmacen::Insercion)?;

        Ok(informe)
    }

    // --- Sincronización del libro (Entrega 8) -----------------------------

    pub fn lotes_ya_leidos(&self) -> Result<Vec<String>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare("SELECT lote_id FROM sync_libro_lotes_leidos ORDER BY lote_id")
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map([], |fila| fila.get(0))
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// `true` si ya se aplicó un lote con este id.
    pub fn lote_ya_leido(&self, lote_id: &str) -> Result<bool, ErrorAlmacen> {
        self.conexion
            .query_row(
                "SELECT 1 FROM sync_libro_lotes_leidos WHERE lote_id = ?1",
                params![lote_id],
                |_| Ok(()),
            )
            .optional()
            .map(|fila| fila.is_some())
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Marca un lote como leído.
    pub fn marcar_lote_leido(&self, lote_id: &str, leido_en: &str) -> Result<(), ErrorAlmacen> {
        self.conexion
            .execute(
                "INSERT OR IGNORE INTO sync_libro_lotes_leidos (lote_id, leido_en)
                 VALUES (?1, ?2)",
                params![lote_id, leido_en],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        Ok(())
    }

    /// Ids de eventos de este dispositivo que ya se publicaron.
    pub fn eventos_ya_enviados(&self) -> Result<Vec<String>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare("SELECT evento_id FROM sync_libro_eventos_enviados")
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map([], |fila| fila.get(0))
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Marca eventos como enviados tras publicar un lote.
    pub fn marcar_eventos_enviados(
        &mut self,
        ids: &[String],
        enviado_en: &str,
    ) -> Result<(), ErrorAlmacen> {
        let tx = self
            .conexion
            .transaction()
            .map_err(ErrorAlmacen::Insercion)?;

        for id in ids {
            tx.execute(
                "INSERT OR IGNORE INTO sync_libro_eventos_enviados (evento_id, enviado_en)
                 VALUES (?1, ?2)",
                params![id, enviado_en],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        }

        tx.commit().map_err(ErrorAlmacen::Insercion)?;
        Ok(())
    }

    /// Destino configurado para sincronizar el libro, sin credenciales.
    pub fn destino_libro(&self) -> Result<Option<DestinoLibro>, ErrorAlmacen> {
        self.conexion
            .query_row(
                "SELECT tipo, destino FROM sync_libro_destino WHERE id = 1",
                [],
                |fila| {
                    let tipo: String = fila.get(0)?;
                    let destino: String = fila.get(1)?;
                    Ok((tipo, destino))
                },
            )
            .optional()
            .map_err(ErrorAlmacen::Lectura)?
            .map(|(tipo, destino)| {
                let tipo = match tipo.as_str() {
                    "git" => TipoDestinoLibro::Git,
                    _ => TipoDestinoLibro::Carpeta,
                };
                Ok(DestinoLibro { tipo, destino })
            })
            .transpose()
    }

    /// Guarda (o reemplaza) el destino configurado.
    pub fn configurar_destino_libro(&self, destino: &DestinoLibro) -> Result<(), ErrorAlmacen> {
        let tipo = match destino.tipo {
            TipoDestinoLibro::Git => "git",
            TipoDestinoLibro::Carpeta => "carpeta",
        };
        self.conexion
            .execute(
                "INSERT INTO sync_libro_destino (id, tipo, destino) VALUES (1, ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET tipo = excluded.tipo, destino = excluded.destino",
                params![tipo, destino.destino],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        Ok(())
    }

    /// Fecha de la última sincronización del libro exitosa, si hubo alguna.
    pub fn ultima_sincronizacion_libro(&self) -> Result<Option<String>, ErrorAlmacen> {
        self.conexion
            .query_row(
                "SELECT ultima_sincronizacion FROM sync_libro_estado WHERE id = 1",
                [],
                |fila| fila.get(0),
            )
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Registra el momento de una sincronización del libro exitosa.
    pub fn marcar_sincronizado_libro(&self, momento: &str) -> Result<(), ErrorAlmacen> {
        self.conexion
            .execute(
                "UPDATE sync_libro_estado SET ultima_sincronizacion = ?1 WHERE id = 1",
                params![momento],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        Ok(())
    }
}

/// Compara dos textos JSON por contenido interpretado, no por texto: el
/// orden de las claves puede variar entre dispositivos y no debe importar.
fn contenido_json_igual(a: &str, b: &str) -> bool {
    match (
        serde_json::from_str::<serde_json::Value>(a),
        serde_json::from_str::<serde_json::Value>(b),
    ) {
        (Ok(a), Ok(b)) => a == b,
        // Si alguno no es JSON válido (no debería pasar: `datos` siempre
        // se guarda como JSON), se cae a comparar el texto tal cual.
        _ => a == b,
    }
}

/// Migra el esquema de la versión 1 (Entrega 2, sin `cuenta_id`) a la
/// versión 2: agrega la columna `cuenta_id` (con índice), rellenándola para
/// las filas ya existentes a partir del `cuenta_id` que ya traía su JSON en
/// `datos`, sin perder ninguna fila. No hace nada si el esquema ya está en
/// la versión 2 o más (idempotente, igual que el resto de `abrir`).
///
/// SQLite no permite `ALTER TABLE ... ADD COLUMN` seguido de un `UPDATE`
/// aquí, porque el trigger `eventos_sin_update` lo rechazaría; en su lugar
/// se reconstruye la tabla completa (crear la nueva con la columna ya
/// resuelta, copiar, borrar la vieja, renombrar), que es el patrón estándar
/// de SQLite para este tipo de cambio y no pasa por ningún UPDATE.
fn migrar_a_v2(conexion: &Connection) -> Result<(), ErrorAlmacen> {
    const VERSION_V2: i64 = 2;

    let version: i64 = conexion
        .query_row("PRAGMA user_version", [], |fila| fila.get(0))
        .map_err(ErrorAlmacen::Esquema)?;

    if version >= VERSION_V2 {
        return Ok(());
    }

    conexion
        .execute_batch(
            "
            CREATE TABLE eventos_v2 (
                secuencia      INTEGER PRIMARY KEY AUTOINCREMENT,
                id             TEXT NOT NULL UNIQUE,
                tipo           TEXT NOT NULL,
                registrado_en  TEXT NOT NULL,
                dispositivo    TEXT NOT NULL,
                datos          TEXT NOT NULL,
                cuenta_id      TEXT
            );

            INSERT INTO eventos_v2
                (secuencia, id, tipo, registrado_en, dispositivo, datos, cuenta_id)
            SELECT
                secuencia, id, tipo, registrado_en, dispositivo, datos,
                json_extract(datos, '$.cuenta_id')
            FROM eventos;

            DROP TABLE eventos;
            ALTER TABLE eventos_v2 RENAME TO eventos;

            CREATE INDEX IF NOT EXISTS idx_eventos_cuenta_id ON eventos(cuenta_id);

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
            ",
        )
        .map_err(ErrorAlmacen::Esquema)?;

    conexion
        .pragma_update(None, "user_version", VERSION_V2)
        .map_err(ErrorAlmacen::Esquema)?;

    Ok(())
}

/// Migra el esquema de la versión 2 a la 3 (Entrega 7): agrega `origen_id`
/// a `eventos` (misma técnica de reconstrucción que [`migrar_a_v2`], por
/// el trigger de solo-inserción) y crea las tablas nuevas de
/// sincronización (`estado_sincronizacion`, `cuenta_por_grupo`,
/// `pendientes_de_aplicar`, `cola_gastos`). No pierde ninguna fila de
/// `eventos`; no hace nada si el esquema ya está en la versión 3 o más.
fn migrar_a_v3(conexion: &Connection) -> Result<(), ErrorAlmacen> {
    const VERSION_V3: i64 = 3;

    let version: i64 = conexion
        .query_row("PRAGMA user_version", [], |fila| fila.get(0))
        .map_err(ErrorAlmacen::Esquema)?;

    if version >= VERSION_V3 {
        return Ok(());
    }

    conexion
        .execute_batch(
            "
            CREATE TABLE eventos_v3 (
                secuencia      INTEGER PRIMARY KEY AUTOINCREMENT,
                id             TEXT NOT NULL UNIQUE,
                tipo           TEXT NOT NULL,
                registrado_en  TEXT NOT NULL,
                dispositivo    TEXT NOT NULL,
                datos          TEXT NOT NULL,
                cuenta_id      TEXT,
                origen_id      TEXT
            );

            INSERT INTO eventos_v3
                (secuencia, id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
            SELECT
                secuencia, id, tipo, registrado_en, dispositivo, datos, cuenta_id,
                json_extract(datos, '$.origen_id')
            FROM eventos;

            DROP TABLE eventos;
            ALTER TABLE eventos_v3 RENAME TO eventos;

            CREATE INDEX IF NOT EXISTS idx_eventos_cuenta_id ON eventos(cuenta_id);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_eventos_origen_id ON eventos(origen_id);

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

            -- Fila única (id = 1): cursor en 0 si nunca se sincronizó.
            CREATE TABLE IF NOT EXISTS estado_sincronizacion (
                id                     INTEGER PRIMARY KEY CHECK (id = 1),
                cursor                 INTEGER NOT NULL DEFAULT 0,
                ultima_sincronizacion  TEXT
            );
            INSERT OR IGNORE INTO estado_sincronizacion (id, cursor, ultima_sincronizacion)
                VALUES (1, 0, NULL);

            -- Elección local de cuenta por grupo: se puede cambiar.
            CREATE TABLE IF NOT EXISTS cuenta_por_grupo (
                grupo_id   TEXT PRIMARY KEY,
                cuenta_id  TEXT NOT NULL
            );

            -- Partes de gasto de grupo sin cuenta elegida todavía. No se
            -- pierden: se aplican al elegir cuenta (ver
            -- AlmacenEventosSqlite::aplicar_lote).
            CREATE TABLE IF NOT EXISTS pendientes_de_aplicar (
                origen_id  TEXT PRIMARY KEY,
                grupo_id   TEXT NOT NULL,
                datos      TEXT NOT NULL,
                llegada    TEXT NOT NULL
            );

            -- Gastos de grupo encolados para enviar al servidor sin
            -- conexión (solo datos de la Entrega 6, nada del libro
            -- personal). `orden` preserva el orden de encolado.
            CREATE TABLE IF NOT EXISTS cola_gastos (
                orden                INTEGER PRIMARY KEY AUTOINCREMENT,
                clave_idempotencia   TEXT NOT NULL UNIQUE,
                datos                TEXT NOT NULL,
                estado               TEXT NOT NULL DEFAULT 'pendiente'
                    CHECK (estado IN ('pendiente', 'enviado', 'rechazado')),
                motivo_rechazo       TEXT,
                creado_en            TEXT NOT NULL,
                actualizado_en       TEXT NOT NULL
            );
            ",
        )
        .map_err(ErrorAlmacen::Esquema)?;

    conexion
        .pragma_update(None, "user_version", 3_i64)
        .map_err(ErrorAlmacen::Esquema)?;

    Ok(())
}

/// Migra el esquema de la versión 3 a la 4 (Entrega 8): agrega el índice
/// que hace rápido el nuevo orden determinista de `listar`
/// (`registrado_en, dispositivo, id`, ver `AlmacenEventosSqlite::listar`) y
/// las tablas de sincronización del libro entre dispositivos por Git o
/// carpeta compartida (`sync_libro_*`). No tocan ninguna fila de `eventos`
/// (solo agrega un índice, no una columna, así que no hace falta
/// reconstruir la tabla); no hace nada si el esquema ya está en la versión
/// 4 o más.
///
/// Los nombres `sync_libro_*` evitan chocar con `estado_sincronizacion`
/// (Entrega 7): esa tabla es el cursor de `GET /cambios` del servidor para
/// gastos de grupo, una sincronización completamente distinta.
fn migrar_a_v4(conexion: &Connection) -> Result<(), ErrorAlmacen> {
    let version: i64 = conexion
        .query_row("PRAGMA user_version", [], |fila| fila.get(0))
        .map_err(ErrorAlmacen::Esquema)?;

    if version >= VERSION_ESQUEMA {
        return Ok(());
    }

    conexion
        .execute_batch(
            "
            CREATE INDEX IF NOT EXISTS idx_eventos_orden
                ON eventos(registrado_en, dispositivo, id);

            -- Lotes de otros dispositivos ya fusionados: no se vuelven a
            -- aplicar.
            CREATE TABLE IF NOT EXISTS sync_libro_lotes_leidos (
                lote_id   TEXT PRIMARY KEY,
                leido_en  TEXT NOT NULL
            );

            -- Eventos de este dispositivo ya publicados: el próximo lote
            -- que se envíe no los repite.
            CREATE TABLE IF NOT EXISTS sync_libro_eventos_enviados (
                evento_id   TEXT PRIMARY KEY,
                enviado_en  TEXT NOT NULL
            );

            -- Destino configurado, sin credenciales ni frase de cifrado
            -- (esas viven en el almacén de secretos, no en SQLite).
            CREATE TABLE IF NOT EXISTS sync_libro_destino (
                id       INTEGER PRIMARY KEY CHECK (id = 1),
                tipo     TEXT NOT NULL CHECK (tipo IN ('git', 'carpeta')),
                destino  TEXT NOT NULL
            );

            -- Última sincronización del libro exitosa (fila única).
            CREATE TABLE IF NOT EXISTS sync_libro_estado (
                id                     INTEGER PRIMARY KEY CHECK (id = 1),
                ultima_sincronizacion  TEXT
            );
            INSERT OR IGNORE INTO sync_libro_estado (id, ultima_sincronizacion)
                VALUES (1, NULL);
            ",
        )
        .map_err(ErrorAlmacen::Esquema)?;

    conexion
        .pragma_update(None, "user_version", VERSION_ESQUEMA)
        .map_err(ErrorAlmacen::Esquema)?;

    Ok(())
}

/// Dado un directorio de datos, devuelve la ruta del archivo
/// `cuentas-claras.db`, creando el directorio si no existe.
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
            cuenta_id: None,
            origen_id: None,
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
    fn listar_por_cuenta_filtra_correctamente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let mut de_c1 = evento_de_prueba("1", "MovimientoRegistrado");
        de_c1.cuenta_id = Some("c-1".to_string());
        let mut de_c2 = evento_de_prueba("2", "MovimientoRegistrado");
        de_c2.cuenta_id = Some("c-2".to_string());
        let mut otro_de_c1 = evento_de_prueba("3", "MovimientoRegistrado");
        otro_de_c1.cuenta_id = Some("c-1".to_string());

        almacen.insertar(&de_c1).expect("no se pudo insertar");
        almacen.insertar(&de_c2).expect("no se pudo insertar");
        almacen.insertar(&otro_de_c1).expect("no se pudo insertar");

        let eventos = almacen
            .listar_por_cuenta("c-1")
            .expect("no se pudo listar por cuenta");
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

    /// Simula abrir una base de datos creada por el código de la Entrega 2
    /// (esquema versión 1, sin `cuenta_id`, con un evento `CuentaCreada` ya
    /// guardado) con el código actual: la migración debe agregar la columna
    /// sin perder ese evento, y debe poder encontrarse por `listar_por_cuenta`
    /// gracias al backfill desde el JSON.
    #[test]
    fn migra_una_base_de_entrega_2_sin_perder_sus_cuentas() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("entrega2.db");

        {
            let conexion = Connection::open(&ruta).expect("no se pudo crear la base vieja");
            conexion
                .execute_batch(ESQUEMA_V1_SQL)
                .expect("no se pudo crear el esquema v1");
            conexion
                .execute(
                    "INSERT INTO eventos (id, tipo, registrado_en, dispositivo, datos)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        "evento-e2",
                        "CuentaCreada",
                        "2026-01-01T00:00:00Z",
                        "dispositivo-viejo",
                        r#"{"cuenta_id":"c-vieja","nombre":"Efectivo","tipo":"efectivo","moneda":"USD","saldo_inicial":"10.00"}"#,
                    ],
                )
                .expect("no se pudo insertar el evento viejo");
            // user_version se queda en 0 (nunca se puso a 1 explícitamente
            // en el código de Entrega 2); la migración debe funcionar igual.
        }

        let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir y migrar");

        let todos = almacen.listar().expect("no se pudo listar");
        assert_eq!(todos.len(), 1);
        assert_eq!(todos[0].id, "evento-e2");
        assert_eq!(todos[0].cuenta_id.as_deref(), Some("c-vieja"));

        let de_la_cuenta = almacen
            .listar_por_cuenta("c-vieja")
            .expect("no se pudo listar por cuenta tras migrar");
        assert_eq!(de_la_cuenta.len(), 1);
        assert_eq!(de_la_cuenta[0].id, "evento-e2");
    }

    #[test]
    fn migrar_dos_veces_no_falla_ni_duplica_columnas() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("eventos.db");

        let primero = AlmacenEventosSqlite::abrir(&ruta).expect("primera apertura falló");
        primero
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");
        drop(primero);

        // Reabrir corre `migrar_a_v2` otra vez; como ya está en v2, debe ser
        // un no-op y no debe fallar por "duplicate column name".
        let segundo = AlmacenEventosSqlite::abrir(&ruta).expect("segunda apertura falló");
        assert_eq!(segundo.listar().expect("no se pudo listar").len(), 1);
    }

    // ------------------------------------------------------------------
    // Entrega 7: sincronización (aplicar_lote, cursor, pendientes).
    // ------------------------------------------------------------------

    fn pendiente_de_prueba(origen_id: &str, grupo_id: &str) -> PendienteAlmacenada {
        PendienteAlmacenada {
            origen_id: origen_id.to_string(),
            grupo_id: grupo_id.to_string(),
            datos: r#"{"monto":"10.00"}"#.to_string(),
            llegada: "2026-11-16T12:00:00Z".to_string(),
        }
    }

    #[test]
    fn cursor_empieza_en_cero() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 0);
    }

    #[test]
    fn aplicar_lote_guarda_eventos_pendientes_y_avanza_el_cursor() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .aplicar_lote(
                &[evento_de_prueba("ev-1", "GastoDeGrupoAplicado")],
                &[pendiente_de_prueba("origen-2", "g-1")],
                &[],
                &[],
                5,
                Some("2026-11-16T12:00:00Z"),
            )
            .expect("no se pudo aplicar el lote");

        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 1);
        assert_eq!(
            almacen
                .listar_pendientes()
                .expect("no se pudo listar pendientes")
                .len(),
            1
        );
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 5);
    }

    #[test]
    fn el_mismo_lote_aplicado_dos_veces_deja_el_mismo_estado() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let eventos = [evento_de_prueba("ev-1", "GastoDeGrupoAplicado")];
        let pendientes = [pendiente_de_prueba("origen-2", "g-1")];

        for _ in 0..2 {
            almacen
                .aplicar_lote(
                    &eventos,
                    &pendientes,
                    &[],
                    &[],
                    5,
                    Some("2026-11-16T12:00:00Z"),
                )
                .expect("no se pudo aplicar el lote");
        }

        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 1);
        assert_eq!(
            almacen
                .listar_pendientes()
                .expect("no se pudo listar pendientes")
                .len(),
            1
        );
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 5);
    }

    #[test]
    fn resolver_un_pendiente_lo_quita_de_la_lista() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .aplicar_lote(
                &[],
                &[pendiente_de_prueba("origen-1", "g-1")],
                &[],
                &[],
                1,
                Some("2026-11-16T12:00:00Z"),
            )
            .expect("no se pudo aplicar el primer lote");

        // Se elige cuenta para g-1: el pendiente se convierte en evento.
        almacen
            .aplicar_lote(
                &[evento_de_prueba("ev-1", "GastoDeGrupoAplicado")],
                &[],
                &["origen-1".to_string()],
                &[],
                1,
                Some("2026-11-16T12:05:00Z"),
            )
            .expect("no se pudo aplicar el segundo lote");

        assert!(
            almacen
                .listar_pendientes()
                .expect("no se pudo listar pendientes")
                .is_empty()
        );
        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 1);
    }

    #[test]
    fn guarda_la_cuenta_elegida_por_grupo() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        almacen
            .aplicar_lote(
                &[],
                &[],
                &[],
                &[CuentaDeGrupo {
                    grupo_id: "grupo-1".to_string(),
                    cuenta_id: "cuenta-1".to_string(),
                }],
                0,
                None,
            )
            .expect("no se pudo guardar la cuenta del grupo");

        assert_eq!(
            almacen
                .cuenta_de_grupo("grupo-1")
                .expect("no se pudo leer la cuenta"),
            Some("cuenta-1".to_string())
        );
        let sincronizado_en: Option<String> = almacen
            .conexion
            .query_row(
                "SELECT ultima_sincronizacion FROM estado_sincronizacion WHERE id = 1",
                [],
                |fila| fila.get(0),
            )
            .expect("no se pudo leer la última sincronización");
        assert_eq!(sincronizado_en, None);
    }

    #[test]
    fn reiniciar_el_cursor_y_reaplicar_el_mismo_lote_no_duplica() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let eventos = [evento_de_prueba("ev-1", "GastoDeGrupoAplicado")];

        almacen
            .aplicar_lote(&eventos, &[], &[], &[], 5, Some("2026-11-16T12:00:00Z"))
            .expect("no se pudo aplicar el lote");

        // "reiniciar_cursor" (comando de Angel): solo afecta el cursor, los
        // eventos ya guardados no se tocan.
        almacen
            .conexion
            .execute(
                "UPDATE estado_sincronizacion SET cursor = 0, ultima_sincronizacion = NULL",
                [],
            )
            .expect("no se pudo reiniciar el cursor");
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 0);

        // Reaplicar el mismo lote (mismo `id` de evento) no debe duplicar
        // nada, gracias a INSERT OR IGNORE (INV-13).
        almacen
            .aplicar_lote(&eventos, &[], &[], &[], 5, Some("2026-11-16T12:10:00Z"))
            .expect("no se pudo reaplicar el lote");

        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 1);
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 5);
    }

    #[test]
    fn si_falla_a_mitad_del_lote_no_queda_nada_a_medias() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        // La elección de cuenta falla después de insertar eventos,
        // guardar pendientes y resolver un pendiente. La transacción debe
        // revertir también todo lo que ya se había escrito.
        almacen
            .conexion
            .execute_batch(
                "CREATE TRIGGER fallo_al_guardar_cuenta
                 BEFORE INSERT ON cuenta_por_grupo
                 BEGIN
                     SELECT RAISE(ABORT, 'falla de prueba');
                 END;",
            )
            .expect("no se pudo preparar la falla");

        let resultado = almacen.aplicar_lote(
            &[evento_de_prueba("ev-1", "GastoDeGrupoAplicado")],
            &[pendiente_de_prueba("origen-1", "g-1")],
            &[],
            &[CuentaDeGrupo {
                grupo_id: "g-1".to_string(),
                cuenta_id: "c-1".to_string(),
            }],
            5,
            Some("2026-11-16T12:00:00Z"),
        );

        assert!(resultado.is_err());
        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 0);
        assert!(
            almacen
                .listar_pendientes()
                .expect("no se pudo listar pendientes")
                .is_empty()
        );
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 0);
        assert_eq!(
            almacen
                .cuenta_de_grupo("g-1")
                .expect("no se pudo leer la cuenta"),
            None
        );
    }

    /// Simula abrir una base de la Entrega 6 (esquema versión 2, con
    /// `cuenta_id` pero sin nada de sincronización) con el código actual:
    /// la migración a v3 debe agregar `origen_id` y las tablas nuevas sin
    /// perder el evento ya guardado.
    #[test]
    fn migra_una_base_de_entrega_6_sin_perder_sus_datos() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("entrega6.db");

        {
            let conexion = Connection::open(&ruta).expect("no se pudo crear la base vieja");
            conexion
                .execute_batch(
                    "
                    CREATE TABLE eventos (
                        secuencia      INTEGER PRIMARY KEY AUTOINCREMENT,
                        id             TEXT NOT NULL UNIQUE,
                        tipo           TEXT NOT NULL,
                        registrado_en  TEXT NOT NULL,
                        dispositivo    TEXT NOT NULL,
                        datos          TEXT NOT NULL,
                        cuenta_id      TEXT
                    );
                    CREATE INDEX idx_eventos_cuenta_id ON eventos(cuenta_id);
                    ",
                )
                .expect("no se pudo crear el esquema v2");
            conexion
                .execute(
                    "INSERT INTO eventos (id, tipo, registrado_en, dispositivo, datos, cuenta_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        "evento-e6",
                        "CuentaCreada",
                        "2026-01-01T00:00:00Z",
                        "dispositivo-viejo",
                        r#"{"cuenta_id":"c-vieja","nombre":"Efectivo","tipo":"efectivo","moneda":"USD","saldo_inicial":"10.00"}"#,
                        "c-vieja",
                    ],
                )
                .expect("no se pudo insertar el evento viejo");
            conexion
                .pragma_update(None, "user_version", 2_i64)
                .expect("no se pudo fijar user_version");
        }

        let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir y migrar");

        let todos = almacen.listar().expect("no se pudo listar");
        assert_eq!(todos.len(), 1);
        assert_eq!(todos[0].id, "evento-e6");
        assert_eq!(todos[0].cuenta_id.as_deref(), Some("c-vieja"));
        assert_eq!(todos[0].origen_id, None);

        // Las tablas y el cursor de sincronización ya existen, listos para
        // usarse, sin haber tocado el evento migrado.
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 0);
        assert!(
            almacen
                .listar_pendientes()
                .expect("no se pudo listar pendientes")
                .is_empty()
        );
    }

    // ------------------------------------------------------------------
    // Entrega 8: orden determinista, importación y sync_libro_*.
    // ------------------------------------------------------------------

    #[test]
    fn listar_ordena_por_momento_dispositivo_e_id_no_por_insercion() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        let mut tarde = evento_de_prueba("evento-b", "CuentaCreada");
        tarde.registrado_en = "2026-11-20T09:00:00Z".to_string();
        tarde.dispositivo = "dispositivo-z".to_string();

        let mut temprano = evento_de_prueba("evento-a", "CuentaCreada");
        temprano.registrado_en = "2026-11-20T08:00:00Z".to_string();
        temprano.dispositivo = "dispositivo-a".to_string();

        // Se insertan en el orden contrario al esperado: si `listar` usara
        // el orden de inserción, "evento-b" quedaría primero.
        almacen
            .insertar(&tarde)
            .expect("no se pudo insertar 'tarde'");
        almacen
            .insertar(&temprano)
            .expect("no se pudo insertar 'temprano'");

        let leidos = almacen.listar().expect("no se pudo listar");
        let ids: Vec<&str> = leidos.iter().map(|e| e.id.as_str()).collect();

        assert_eq!(ids, vec!["evento-a", "evento-b"]);
    }

    #[test]
    fn importar_reconoce_lo_existente_sin_duplicar() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let original = evento_de_prueba("ev-1", "CuentaCreada");
        almacen
            .insertar(&original)
            .expect("no se pudo insertar el original");

        let informe = almacen.importar(&[original]).expect("no se pudo importar");

        assert_eq!(informe.nuevos, 0);
        assert_eq!(informe.existentes, 1);
        assert!(informe.rechazados.is_empty());
        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 1);
    }

    #[test]
    fn importar_guarda_lo_nuevo_y_rechaza_el_mismo_id_con_otro_contenido() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let original = evento_de_prueba("ev-1", "CuentaCreada");
        almacen
            .insertar(&original)
            .expect("no se pudo insertar el original");

        let mut en_conflicto = evento_de_prueba("ev-1", "CuentaCreada");
        en_conflicto.datos = r#"{"clave":"otro-valor"}"#.to_string();
        let nuevo = evento_de_prueba("ev-2", "CuentaCreada");

        let informe = almacen
            .importar(&[en_conflicto, nuevo])
            .expect("no se pudo importar");

        assert_eq!(informe.nuevos, 1);
        assert_eq!(informe.existentes, 0);
        assert_eq!(informe.rechazados.len(), 1);
        assert_eq!(informe.rechazados[0].id, "ev-1");

        // El original no cambió, y el rechazo no impidió guardar "ev-2".
        let eventos = almacen.listar().expect("no se pudo listar");
        assert_eq!(eventos.len(), 2);
        assert_eq!(eventos[0], original);
    }

    #[test]
    fn importar_distingue_contenido_por_json_interpretado_no_por_texto() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let mut original = evento_de_prueba("ev-1", "CuentaCreada");
        original.datos = r#"{"a":"1","b":"2"}"#.to_string();
        almacen
            .insertar(&original)
            .expect("no se pudo insertar el original");

        // Mismas claves, otro orden en el texto: debe reconocerse como el
        // mismo contenido (no se compara el texto, sino el JSON).
        let mut mismo_contenido_otro_orden = evento_de_prueba("ev-1", "CuentaCreada");
        mismo_contenido_otro_orden.datos = r#"{"b":"2","a":"1"}"#.to_string();

        let informe = almacen
            .importar(&[mismo_contenido_otro_orden])
            .expect("no se pudo importar");

        assert_eq!(informe.existentes, 1);
        assert!(informe.rechazados.is_empty());
    }

    #[test]
    fn sync_libro_tiene_valores_por_defecto_vacios() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        assert!(!almacen.lote_ya_leido("lote-x").expect("no se pudo leer"));
        assert!(
            almacen
                .eventos_ya_enviados()
                .expect("no se pudo leer")
                .is_empty()
        );
        assert_eq!(almacen.destino_libro().expect("no se pudo leer"), None);
        assert_eq!(
            almacen
                .ultima_sincronizacion_libro()
                .expect("no se pudo leer"),
            None
        );
    }

    /// Simula abrir una base de la Entrega 7 (esquema versión 3, con
    /// `origen_id`, `estado_sincronizacion`, `cuenta_por_grupo`,
    /// `pendientes_de_aplicar` y `cola_gastos`, pero sin nada de la
    /// Entrega 8) con el código actual: la migración a v4 debe agregar el
    /// índice y las tablas `sync_libro_*` sin perder ningún dato de la
    /// Entrega 7.
    #[test]
    fn migra_una_base_de_entrega_7_sin_perder_sus_datos() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("entrega7.db");

        {
            let conexion = Connection::open(&ruta).expect("no se pudo crear la base vieja");
            conexion
                .execute_batch(
                    "
                    CREATE TABLE eventos (
                        secuencia      INTEGER PRIMARY KEY AUTOINCREMENT,
                        id             TEXT NOT NULL UNIQUE,
                        tipo           TEXT NOT NULL,
                        registrado_en  TEXT NOT NULL,
                        dispositivo    TEXT NOT NULL,
                        datos          TEXT NOT NULL,
                        cuenta_id      TEXT,
                        origen_id      TEXT
                    );
                    CREATE INDEX idx_eventos_cuenta_id ON eventos(cuenta_id);
                    CREATE UNIQUE INDEX idx_eventos_origen_id ON eventos(origen_id);

                    CREATE TABLE estado_sincronizacion (
                        id                     INTEGER PRIMARY KEY CHECK (id = 1),
                        cursor                 INTEGER NOT NULL DEFAULT 0,
                        ultima_sincronizacion  TEXT
                    );
                    INSERT INTO estado_sincronizacion (id, cursor, ultima_sincronizacion)
                        VALUES (1, 9, '2026-11-20T08:00:00Z');

                    CREATE TABLE cuenta_por_grupo (
                        grupo_id   TEXT PRIMARY KEY,
                        cuenta_id  TEXT NOT NULL
                    );
                    INSERT INTO cuenta_por_grupo (grupo_id, cuenta_id)
                        VALUES ('g-1', 'c-1');

                    CREATE TABLE pendientes_de_aplicar (
                        origen_id  TEXT PRIMARY KEY,
                        grupo_id   TEXT NOT NULL,
                        datos      TEXT NOT NULL,
                        llegada    TEXT NOT NULL
                    );
                    ",
                )
                .expect("no se pudo crear el esquema v3");
            conexion
                .execute(
                    "INSERT INTO eventos (id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        "evento-e7",
                        "GastoDeGrupoAplicado",
                        "2026-11-20T08:00:00Z",
                        "dispositivo-viejo",
                        r#"{"monto":"33.33"}"#,
                        "c-1",
                        "origen-servidor-1",
                    ],
                )
                .expect("no se pudo insertar el evento viejo");
            conexion
                .pragma_update(None, "user_version", 3_i64)
                .expect("no se pudo fijar user_version");
        }

        let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir y migrar");

        // Nada de la Entrega 7 se perdió.
        let todos = almacen.listar().expect("no se pudo listar");
        assert_eq!(todos.len(), 1);
        assert_eq!(todos[0].id, "evento-e7");
        assert_eq!(todos[0].origen_id.as_deref(), Some("origen-servidor-1"));
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 9);
        assert_eq!(
            almacen
                .cuenta_de_grupo("g-1")
                .expect("no se pudo leer la cuenta"),
            Some("c-1".to_string())
        );

        // Las tablas y el índice de la Entrega 8 ya existen y funcionan.
        assert!(!almacen.lote_ya_leido("lote-1").expect("no se pudo leer"));
        almacen
            .marcar_lote_leido("lote-1", "2026-11-24T10:00:00Z")
            .expect("no se pudo marcar el lote");
        assert!(almacen.lote_ya_leido("lote-1").expect("no se pudo leer"));
    }

    #[test]
    fn migrar_a_v4_dos_veces_no_falla_ni_duplica_tablas() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("eventos.db");

        let primero = AlmacenEventosSqlite::abrir(&ruta).expect("primera apertura falló");
        primero
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");
        drop(primero);

        let segundo = AlmacenEventosSqlite::abrir(&ruta).expect("segunda apertura falló");
        assert_eq!(segundo.listar().expect("no se pudo listar").len(), 1);
    }
}
