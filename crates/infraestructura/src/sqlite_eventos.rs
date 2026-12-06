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
const VERSION_ESQUEMA: i64 = 5;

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
        migrar_a_v5(&conexion)?;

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

    /// Categoría elegida para los gastos de un grupo (Entrega 9), si hay
    /// alguna. No decide el comportamiento por defecto ("Otros gastos"):
    /// ese es del núcleo, no de este almacén.
    pub fn categoria_de_grupo(&self, grupo_id: &str) -> Result<Option<String>, ErrorAlmacen> {
        let fila: Option<Option<String>> = self
            .conexion
            .query_row(
                "SELECT categoria_id FROM cuenta_por_grupo WHERE grupo_id = ?1",
                params![grupo_id],
                |fila| fila.get(0),
            )
            .optional()
            .map_err(ErrorAlmacen::Lectura)?;

        Ok(fila.flatten())
    }

    /// Guarda (o quita, con `None`) la categoría elegida para un grupo.
    /// Solo tiene efecto si el grupo ya tiene una cuenta elegida (la fila
    /// de `cuenta_por_grupo` ya existe); si no, no hace nada: elegir
    /// cuenta y categoría en qué orden lo decide la interfaz, no el
    /// almacén.
    pub fn asignar_categoria_a_grupo(
        &self,
        grupo_id: &str,
        categoria_id: Option<&str>,
    ) -> Result<(), ErrorAlmacen> {
        self.conexion
            .execute(
                "UPDATE cuenta_por_grupo SET categoria_id = ?1 WHERE grupo_id = ?2",
                params![categoria_id, grupo_id],
            )
            .map_err(ErrorAlmacen::Insercion)?;
        Ok(())
    }

    /// Movimientos de una cuenta cuya fecha de negocio cae en
    /// `[desde, hasta]` ("AAAA-MM-DD"), en orden cronológico — estado de
    /// cuenta. Usa `idx_eventos_mov_cuenta_fecha`.
    pub fn movimientos_de_cuenta_en_rango(
        &self,
        cuenta_id: &str,
        desde: &str,
        hasta: &str,
    ) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 WHERE tipo = 'MovimientoRegistrado' AND cuenta_id = ?1
                     AND fecha_mov BETWEEN ?2 AND ?3
                 ORDER BY fecha_mov ASC, dispositivo ASC, id ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map(params![cuenta_id, desde, hasta], Self::fila_a_evento)
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Gastos de alguna de estas categorías (pensado para una categoría y
    /// sus subcategorías) en un mes ("AAAA-MM") — alimenta el avance del
    /// mes. Usa `idx_eventos_gastos_categoria_mes`.
    pub fn gastos_de_categorias_en_mes(
        &self,
        categoria_ids: &[String],
        mes: &str,
    ) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        if categoria_ids.is_empty() {
            return Ok(Vec::new());
        }

        let marcadores = std::iter::repeat_n("?", categoria_ids.len())
            .collect::<Vec<_>>()
            .join(", ");
        let consulta_sql = format!(
            "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
             FROM eventos
             WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto'
                 AND mes_mov = ? AND categoria_id_mov IN ({marcadores})
             ORDER BY fecha_mov ASC, dispositivo ASC, id ASC"
        );

        let mut consulta = self
            .conexion
            .prepare(&consulta_sql)
            .map_err(ErrorAlmacen::Lectura)?;

        let parametros = std::iter::once(mes.to_string()).chain(categoria_ids.iter().cloned());
        let filas = consulta
            .query_map(rusqlite::params_from_iter(parametros), Self::fila_a_evento)
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Gastos de una categoría en un rango de meses ("AAAA-MM") — informe
    /// de gasto por categoría de un año: se llama una vez por categoría.
    /// Usa `idx_eventos_gastos_categoria_mes`.
    pub fn gastos_de_categoria_en_rango_de_meses(
        &self,
        categoria_id: &str,
        desde_mes: &str,
        hasta_mes: &str,
    ) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto'
                     AND categoria_id_mov = ?1 AND mes_mov BETWEEN ?2 AND ?3
                 ORDER BY fecha_mov ASC, dispositivo ASC, id ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map(
                params![categoria_id, desde_mes, hasta_mes],
                Self::fila_a_evento,
            )
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Gastos con nota no vacía: historial para la sugerencia de
    /// categoría. Usa `idx_eventos_gastos_con_nota`. El filtro final por
    /// origen (a mano vs. sugerido) no es de este almacén.
    pub fn historial_de_notas_de_gastos(&self) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto'
                     AND nota_mov IS NOT NULL AND nota_mov <> ''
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

    /// Eventos de ciclo de vida de una categoría (renombrar, archivar,
    /// eliminar), en el orden determinista (nunca el de inserción local):
    /// de él depende la proyección para saber el estado actual de la
    /// categoría. Usa `idx_eventos_categoria_eventos`.
    pub fn eventos_de_categoria(
        &self,
        categoria_id: &str,
    ) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 WHERE tipo IN ('CategoriaRenombrada', 'CategoriaArchivada', 'CategoriaEliminada')
                     AND categoria_id_mov = ?1
                 ORDER BY registrado_en ASC, dispositivo ASC, id ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map(params![categoria_id], Self::fila_a_evento)
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
            .map_err(ErrorAlmacen::Lectura)
    }

    /// Eventos de presupuesto de una categoría, en el orden determinista:
    /// de él depende saber cuál es el límite vigente. Usa
    /// `idx_eventos_presupuestos`.
    pub fn eventos_de_presupuesto(
        &self,
        categoria_id: &str,
    ) -> Result<Vec<EventoAlmacenado>, ErrorAlmacen> {
        let mut consulta = self
            .conexion
            .prepare(
                "SELECT id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id
                 FROM eventos
                 WHERE tipo IN ('PresupuestoDefinido', 'PresupuestoQuitado')
                     AND categoria_id_mov = ?1
                 ORDER BY registrado_en ASC, dispositivo ASC, id ASC",
            )
            .map_err(ErrorAlmacen::Lectura)?;

        let filas = consulta
            .query_map(params![categoria_id], Self::fila_a_evento)
            .map_err(ErrorAlmacen::Lectura)?;

        filas
            .collect::<Result<Vec<_>, _>>()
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
    const VERSION_V4: i64 = 4;

    let version: i64 = conexion
        .query_row("PRAGMA user_version", [], |fila| fila.get(0))
        .map_err(ErrorAlmacen::Esquema)?;

    if version >= VERSION_V4 {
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
        .pragma_update(None, "user_version", VERSION_V4)
        .map_err(ErrorAlmacen::Esquema)?;

    Ok(())
}

/// Migra el esquema de la versión 4 a la 5 (Entrega 9): agrega columnas
/// generadas `VIRTUAL` sobre `eventos` (ALTER TABLE solo admite VIRTUAL, no
/// STORED) para leer rápido sin tocar ningún evento ni los triggers de
/// inmutabilidad, los índices parciales que las usan, y `categoria_id` a
/// `cuenta_por_grupo`.
///
/// Las columnas generadas usan `json_extract` sobre `datos`. Esto es seguro
/// porque `datos` siempre es JSON válido por construcción: lo produce
/// `serde_json::to_string` sobre un evento tipado antes de guardarlo (o,
/// para eventos importados, el formato ya se valida completo antes de que
/// `importar`/`insertar` los reciban) — nunca texto arbitrario. Si algún
/// día eso dejara de ser cierto, `json_extract` lanzaría error al leer esa
/// fila en vez de devolver NULL, y habría que pasar a índices sobre
/// expresiones con `json_valid(datos)` de guarda; no es necesario hoy.
///
/// Varios tipos de evento comparten la misma clave JSON (por ejemplo
/// `categoria_id` aparece en `MovimientoRegistrado`, `CategoriaRenombrada`,
/// `CategoriaArchivada`, `CategoriaEliminada`, `PresupuestoDefinido` y
/// `PresupuestoQuitado`), así que una sola columna generada sirve para
/// todos: los índices parciales (`WHERE tipo = ...`) son los que separan
/// cada uso. No hace falta tocar esta migración cuando Daniela agregue
/// esos eventos al dominio: al ser `VIRTUAL`, la columna ya lee lo que
/// encuentre en `datos` sin necesidad de rehacer nada.
fn migrar_a_v5(conexion: &Connection) -> Result<(), ErrorAlmacen> {
    let version: i64 = conexion
        .query_row("PRAGMA user_version", [], |fila| fila.get(0))
        .map_err(ErrorAlmacen::Esquema)?;

    if version >= VERSION_ESQUEMA {
        return Ok(());
    }

    conexion
        .execute_batch(
            "
            -- Clave de categoría de cualquier evento que la tenga
            -- (movimientos, eventos de categoría y de presupuesto).
            ALTER TABLE eventos ADD COLUMN categoria_id_mov TEXT
                GENERATED ALWAYS AS (json_extract(datos, '$.categoria_id')) VIRTUAL;

            -- Fecha de negocio del evento ('AAAA-MM-DD'), cuando la tiene.
            ALTER TABLE eventos ADD COLUMN fecha_mov TEXT
                GENERATED ALWAYS AS (json_extract(datos, '$.fecha')) VIRTUAL;

            -- Mes de esa fecha ('AAAA-MM'), para el avance del mes y el
            -- informe por categoría.
            ALTER TABLE eventos ADD COLUMN mes_mov TEXT
                GENERATED ALWAYS AS (substr(json_extract(datos, '$.fecha'), 1, 7)) VIRTUAL;

            -- Tipo de movimiento ('gasto'/'ingreso'), cuando el evento lo
            -- tiene. No confundir con la columna `tipo` (el tipo de
            -- EVENTO, p. ej. 'MovimientoRegistrado').
            ALTER TABLE eventos ADD COLUMN tipo_mov TEXT
                GENERATED ALWAYS AS (json_extract(datos, '$.tipo')) VIRTUAL;

            -- Nota del movimiento, para el historial de la sugerencia.
            ALTER TABLE eventos ADD COLUMN nota_mov TEXT
                GENERATED ALWAYS AS (json_extract(datos, '$.nota')) VIRTUAL;

            -- Movimientos de una cuenta en un rango de fechas (estado de
            -- cuenta).
            CREATE INDEX IF NOT EXISTS idx_eventos_mov_cuenta_fecha
                ON eventos(cuenta_id, fecha_mov)
                WHERE tipo = 'MovimientoRegistrado';

            -- Gastos de una o varias categorías en un mes (avance del mes,
            -- categoría + subcategorías) o de una categoría en un rango de
            -- meses (informe anual, una consulta por categoría).
            CREATE INDEX IF NOT EXISTS idx_eventos_gastos_categoria_mes
                ON eventos(categoria_id_mov, mes_mov)
                WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto';

            -- Gastos con nota no vacía: historial de la sugerencia.
            CREATE INDEX IF NOT EXISTS idx_eventos_gastos_con_nota
                ON eventos(nota_mov)
                WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto'
                    AND nota_mov IS NOT NULL AND nota_mov <> '';

            -- Eventos de ciclo de vida de una categoría (renombrar,
            -- archivar, eliminar), por categoria_id.
            CREATE INDEX IF NOT EXISTS idx_eventos_categoria_eventos
                ON eventos(categoria_id_mov)
                WHERE tipo IN ('CategoriaRenombrada', 'CategoriaArchivada', 'CategoriaEliminada');

            -- Eventos de presupuesto, por categoria_id.
            CREATE INDEX IF NOT EXISTS idx_eventos_presupuestos
                ON eventos(categoria_id_mov)
                WHERE tipo IN ('PresupuestoDefinido', 'PresupuestoQuitado');

            -- Categoría elegida para un grupo, además de la cuenta. Solo
            -- local: no viaja en exportación ni en sincronización. Sin
            -- elección, el comportamiento por defecto ('Otros gastos') lo
            -- decide el núcleo, no esta tabla.
            ALTER TABLE cuenta_por_grupo ADD COLUMN categoria_id TEXT;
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

    // ------------------------------------------------------------------
    // Entrega 9: columnas generadas, índices parciales y categoria_id en
    // cuenta_por_grupo.
    //
    // Los eventos de categoría y presupuesto todavía no existen en el
    // dominio (son de Daniela): se construyen aquí a mano, como JSON
    // genérico, siguiendo exactamente el contrato de campos acordado. El
    // almacén no necesita conocer esos tipos para guardarlos ni para que
    // las columnas generadas los lean.
    // ------------------------------------------------------------------

    /// Evento `MovimientoRegistrado` a mano, con los campos que leen las
    /// columnas generadas.
    fn evento_movimiento(
        id: &str,
        cuenta_id: &str,
        categoria_id: &str,
        tipo_mov: &str,
        fecha: &str,
        nota: Option<&str>,
    ) -> EventoAlmacenado {
        let nota_json = match nota {
            Some(texto) => format!(r#","nota":"{texto}""#),
            None => String::new(),
        };
        EventoAlmacenado {
            id: id.to_string(),
            tipo: "MovimientoRegistrado".to_string(),
            registrado_en: format!("{fecha}T12:00:00Z"),
            dispositivo: "dispositivo-prueba".to_string(),
            datos: format!(
                r#"{{"movimiento_id":"{id}","cuenta_id":"{cuenta_id}","tipo":"{tipo_mov}","monto":"10.00","fecha":"{fecha}","categoria_id":"{categoria_id}"{nota_json}}}"#
            ),
            cuenta_id: Some(cuenta_id.to_string()),
            origen_id: None,
        }
    }

    /// Evento de ciclo de vida de categoría a mano (`CategoriaRenombrada`,
    /// `CategoriaArchivada` o `CategoriaEliminada`): comparten la clave
    /// `categoria_id`.
    fn evento_categoria(
        id: &str,
        tipo: &str,
        categoria_id: &str,
        registrado_en: &str,
    ) -> EventoAlmacenado {
        EventoAlmacenado {
            id: id.to_string(),
            tipo: tipo.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: "dispositivo-prueba".to_string(),
            datos: format!(r#"{{"categoria_id":"{categoria_id}"}}"#),
            cuenta_id: None,
            origen_id: None,
        }
    }

    /// Evento de presupuesto a mano (`PresupuestoDefinido`/`PresupuestoQuitado`).
    fn evento_presupuesto(
        id: &str,
        tipo: &str,
        categoria_id: &str,
        registrado_en: &str,
    ) -> EventoAlmacenado {
        EventoAlmacenado {
            id: id.to_string(),
            tipo: tipo.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: "dispositivo-prueba".to_string(),
            datos: format!(
                r#"{{"categoria_id":"{categoria_id}","limite":"500.00","moneda":"USD","umbral":"0.8","desde_mes":"2026-11"}}"#
            ),
            cuenta_id: None,
            origen_id: None,
        }
    }

    #[test]
    fn movimientos_de_cuenta_en_rango_filtra_por_cuenta_y_fecha_en_orden() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_movimiento(
                "m-1",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-05",
                None,
            ))
            .unwrap();
        almacen
            .insertar(&evento_movimiento(
                "m-2",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-20",
                None,
            ))
            .unwrap();
        // Fuera del rango.
        almacen
            .insertar(&evento_movimiento(
                "m-3",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-12-01",
                None,
            ))
            .unwrap();
        // Otra cuenta: no debe aparecer.
        almacen
            .insertar(&evento_movimiento(
                "m-4",
                "c-2",
                "cat-comida",
                "gasto",
                "2026-11-10",
                None,
            ))
            .unwrap();

        let eventos = almacen
            .movimientos_de_cuenta_en_rango("c-1", "2026-11-01", "2026-11-30")
            .expect("no se pudo consultar");

        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["m-1", "m-2"]);
    }

    #[test]
    fn gastos_de_categorias_en_mes_incluye_subcategorias_y_excluye_ingresos() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_movimiento(
                "m-1",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-05",
                None,
            ))
            .unwrap();
        almacen
            .insertar(&evento_movimiento(
                "m-2",
                "c-1",
                "cat-restaurantes",
                "gasto",
                "2026-11-10",
                None,
            ))
            .unwrap();
        // Ingreso: no debe contar para el avance de gasto.
        almacen
            .insertar(&evento_movimiento(
                "m-3",
                "c-1",
                "cat-comida",
                "ingreso",
                "2026-11-12",
                None,
            ))
            .unwrap();
        // Otro mes: no debe aparecer.
        almacen
            .insertar(&evento_movimiento(
                "m-4",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-10-31",
                None,
            ))
            .unwrap();

        let categorias = vec!["cat-comida".to_string(), "cat-restaurantes".to_string()];
        let eventos = almacen
            .gastos_de_categorias_en_mes(&categorias, "2026-11")
            .expect("no se pudo consultar");

        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["m-1", "m-2"]);
    }

    #[test]
    fn gastos_de_categorias_en_mes_con_lista_vacia_no_consulta_nada() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        almacen
            .insertar(&evento_movimiento(
                "m-1",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-05",
                None,
            ))
            .unwrap();

        let eventos = almacen
            .gastos_de_categorias_en_mes(&[], "2026-11")
            .expect("no se pudo consultar");

        assert!(eventos.is_empty());
    }

    #[test]
    fn gastos_de_categoria_en_rango_de_meses_cubre_el_informe_anual() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_movimiento(
                "m-1",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-02-10",
                None,
            ))
            .unwrap();
        almacen
            .insertar(&evento_movimiento(
                "m-2",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-10",
                None,
            ))
            .unwrap();
        // Otra categoría: no debe aparecer.
        almacen
            .insertar(&evento_movimiento(
                "m-3",
                "c-1",
                "cat-transporte",
                "gasto",
                "2026-06-10",
                None,
            ))
            .unwrap();

        let eventos = almacen
            .gastos_de_categoria_en_rango_de_meses("cat-comida", "2026-01", "2026-12")
            .expect("no se pudo consultar");

        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["m-1", "m-2"]);
    }

    #[test]
    fn historial_de_notas_de_gastos_ignora_notas_vacias_o_ausentes() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_movimiento(
                "m-1",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-05",
                Some("almuerzo con Valeria"),
            ))
            .unwrap();
        // Sin nota.
        almacen
            .insertar(&evento_movimiento(
                "m-2",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-06",
                None,
            ))
            .unwrap();
        // Nota vacía.
        almacen
            .insertar(&evento_movimiento(
                "m-3",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-07",
                Some(""),
            ))
            .unwrap();
        // Ingreso con nota: no es un gasto, no debe aparecer.
        almacen
            .insertar(&evento_movimiento(
                "m-4",
                "c-1",
                "cat-comida",
                "ingreso",
                "2026-11-08",
                Some("reembolso"),
            ))
            .unwrap();

        let eventos = almacen
            .historial_de_notas_de_gastos()
            .expect("no se pudo consultar");

        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["m-1"]);
    }

    #[test]
    fn eventos_de_categoria_filtra_por_categoria_en_orden_determinista() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        // Se insertan en el orden contrario al de `registrado_en`.
        almacen
            .insertar(&evento_categoria(
                "ev-2",
                "CategoriaArchivada",
                "cat-comida",
                "2026-11-20T10:00:00Z",
            ))
            .unwrap();
        almacen
            .insertar(&evento_categoria(
                "ev-1",
                "CategoriaRenombrada",
                "cat-comida",
                "2026-11-10T10:00:00Z",
            ))
            .unwrap();
        // Otra categoría: no debe aparecer.
        almacen
            .insertar(&evento_categoria(
                "ev-3",
                "CategoriaRenombrada",
                "cat-transporte",
                "2026-11-15T10:00:00Z",
            ))
            .unwrap();

        let eventos = almacen
            .eventos_de_categoria("cat-comida")
            .expect("no se pudo consultar");

        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["ev-1", "ev-2"]);
    }

    #[test]
    fn eventos_de_presupuesto_filtra_por_categoria() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar(&evento_presupuesto(
                "p-1",
                "PresupuestoDefinido",
                "cat-comida",
                "2026-11-01T08:00:00Z",
            ))
            .unwrap();
        almacen
            .insertar(&evento_presupuesto(
                "p-2",
                "PresupuestoQuitado",
                "cat-comida",
                "2026-11-15T08:00:00Z",
            ))
            .unwrap();
        almacen
            .insertar(&evento_presupuesto(
                "p-3",
                "PresupuestoDefinido",
                "cat-transporte",
                "2026-11-01T08:00:00Z",
            ))
            .unwrap();

        let eventos = almacen
            .eventos_de_presupuesto("cat-comida")
            .expect("no se pudo consultar");

        let ids: Vec<&str> = eventos.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["p-1", "p-2"]);
    }

    #[test]
    fn categoria_de_grupo_es_none_hasta_que_se_asigna_y_requiere_cuenta_elegida() {
        let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        // Sin cuenta elegida para el grupo: asignar categoría no hace nada.
        almacen
            .asignar_categoria_a_grupo("g-1", Some("cat-comida"))
            .expect("no debe fallar aunque no exista la fila");
        assert_eq!(
            almacen.categoria_de_grupo("g-1").expect("no se pudo leer"),
            None
        );

        almacen
            .aplicar_lote(
                &[],
                &[],
                &[],
                &[CuentaDeGrupo {
                    grupo_id: "g-1".to_string(),
                    cuenta_id: "c-1".to_string(),
                }],
                0,
                None,
            )
            .expect("no se pudo elegir cuenta");

        assert_eq!(
            almacen.categoria_de_grupo("g-1").expect("no se pudo leer"),
            None
        );

        almacen
            .asignar_categoria_a_grupo("g-1", Some("cat-comida"))
            .expect("no se pudo asignar la categoría");
        assert_eq!(
            almacen.categoria_de_grupo("g-1").expect("no se pudo leer"),
            Some("cat-comida".to_string())
        );

        almacen
            .asignar_categoria_a_grupo("g-1", None)
            .expect("no se pudo quitar la categoría");
        assert_eq!(
            almacen.categoria_de_grupo("g-1").expect("no se pudo leer"),
            None
        );
    }

    #[test]
    fn triggers_siguen_vigentes_despues_de_migrar_a_v5() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        almacen
            .insertar(&evento_de_prueba("1", "CuentaCreada"))
            .expect("no se pudo insertar");

        let update = almacen
            .conexion
            .execute("UPDATE eventos SET tipo = 'Modificado' WHERE id = '1'", []);
        assert!(update.is_err());

        let delete = almacen
            .conexion
            .execute("DELETE FROM eventos WHERE id = '1'", []);
        assert!(delete.is_err());
    }

    #[test]
    fn migrar_a_v5_dos_veces_no_falla_ni_duplica_columnas_ni_indices() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("eventos.db");

        let primero = AlmacenEventosSqlite::abrir(&ruta).expect("primera apertura falló");
        primero
            .insertar(&evento_movimiento(
                "m-1",
                "c-1",
                "cat-comida",
                "gasto",
                "2026-11-05",
                None,
            ))
            .expect("no se pudo insertar");
        drop(primero);

        let segundo = AlmacenEventosSqlite::abrir(&ruta).expect("segunda apertura falló");
        let eventos = segundo
            .gastos_de_categorias_en_mes(&["cat-comida".to_string()], "2026-11")
            .expect("no se pudo consultar tras reabrir");
        assert_eq!(eventos.len(), 1);
    }

    /// Para cada consulta nueva, `EXPLAIN QUERY PLAN` debe mencionar el
    /// índice parcial correspondiente y nunca un `SCAN` completo de
    /// `eventos`.
    fn plan_de(conexion: &Connection, sql: &str, parametros: &[&dyn rusqlite::ToSql]) -> String {
        let mut consulta = conexion
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .expect("no se pudo preparar EXPLAIN QUERY PLAN");
        let filas = consulta
            .query_map(parametros, |fila| fila.get::<_, String>(3))
            .expect("no se pudo ejecutar EXPLAIN QUERY PLAN");
        filas
            .collect::<Result<Vec<_>, _>>()
            .expect("no se pudo leer el plan")
            .join(" | ")
    }

    #[test]
    fn las_consultas_nuevas_usan_su_indice_parcial_y_no_escanean_la_tabla() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let c = &almacen.conexion;

        let casos: Vec<(&str, &str, Vec<&dyn rusqlite::ToSql>, &str)> = vec![
            (
                "idx_eventos_mov_cuenta_fecha",
                "SELECT id FROM eventos WHERE tipo = 'MovimientoRegistrado' AND cuenta_id = ?1 AND fecha_mov BETWEEN ?2 AND ?3",
                vec![&"c-1", &"2026-11-01", &"2026-11-30"],
                "idx_eventos_mov_cuenta_fecha",
            ),
            (
                "idx_eventos_gastos_categoria_mes (avance del mes)",
                "SELECT id FROM eventos WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto' AND mes_mov = ?1 AND categoria_id_mov IN (?2)",
                vec![&"2026-11", &"cat-comida"],
                "idx_eventos_gastos_categoria_mes",
            ),
            (
                "idx_eventos_gastos_categoria_mes (informe anual)",
                "SELECT id FROM eventos WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto' AND categoria_id_mov = ?1 AND mes_mov BETWEEN ?2 AND ?3",
                vec![&"cat-comida", &"2026-01", &"2026-12"],
                "idx_eventos_gastos_categoria_mes",
            ),
            (
                "idx_eventos_gastos_con_nota",
                "SELECT id FROM eventos WHERE tipo = 'MovimientoRegistrado' AND tipo_mov = 'gasto' AND nota_mov IS NOT NULL AND nota_mov <> ''",
                vec![],
                "idx_eventos_gastos_con_nota",
            ),
            (
                "idx_eventos_categoria_eventos",
                "SELECT id FROM eventos WHERE tipo IN ('CategoriaRenombrada', 'CategoriaArchivada', 'CategoriaEliminada') AND categoria_id_mov = ?1",
                vec![&"cat-comida"],
                "idx_eventos_categoria_eventos",
            ),
            (
                "idx_eventos_presupuestos",
                "SELECT id FROM eventos WHERE tipo IN ('PresupuestoDefinido', 'PresupuestoQuitado') AND categoria_id_mov = ?1",
                vec![&"cat-comida"],
                "idx_eventos_presupuestos",
            ),
        ];

        for (nombre, sql, parametros, indice_esperado) in casos {
            let plan = plan_de(c, sql, &parametros);
            assert!(
                plan.contains(&format!("USING INDEX {indice_esperado}")),
                "{nombre}: se esperaba '{indice_esperado}' en el plan, se obtuvo: {plan}"
            );
            assert!(
                !plan.contains("SCAN TABLE eventos") && !plan.contains("SCAN eventos"),
                "{nombre}: no debería escanear toda la tabla, plan: {plan}"
            );
        }
    }

    /// Simula abrir una base real de la Entrega 8 (esquema versión 4, con
    /// cuentas, movimientos, tasas, partes de grupo aplicadas y la cola de
    /// gastos) con el código actual: la migración a v5 debe agregar las
    /// columnas generadas, los índices y `categoria_id` en
    /// `cuenta_por_grupo`, sin perder ni modificar ningún evento ni dato
    /// de sincronización ya guardado.
    #[test]
    fn migra_una_base_de_entrega_8_sin_perder_sus_datos() {
        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("entrega8.db");

        let eventos_viejos = {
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
                    CREATE INDEX idx_eventos_orden ON eventos(registrado_en, dispositivo, id);

                    CREATE TABLE estado_sincronizacion (
                        id                     INTEGER PRIMARY KEY CHECK (id = 1),
                        cursor                 INTEGER NOT NULL DEFAULT 0,
                        ultima_sincronizacion  TEXT
                    );
                    INSERT INTO estado_sincronizacion (id, cursor, ultima_sincronizacion)
                        VALUES (1, 12, '2026-11-20T08:00:00Z');

                    CREATE TABLE cuenta_por_grupo (
                        grupo_id   TEXT PRIMARY KEY,
                        cuenta_id  TEXT NOT NULL
                    );
                    INSERT INTO cuenta_por_grupo (grupo_id, cuenta_id) VALUES ('g-1', 'c-1');

                    CREATE TABLE pendientes_de_aplicar (
                        origen_id  TEXT PRIMARY KEY,
                        grupo_id   TEXT NOT NULL,
                        datos      TEXT NOT NULL,
                        llegada    TEXT NOT NULL
                    );

                    CREATE TABLE cola_gastos (
                        orden                INTEGER PRIMARY KEY AUTOINCREMENT,
                        clave_idempotencia   TEXT NOT NULL UNIQUE,
                        datos                TEXT NOT NULL,
                        estado               TEXT NOT NULL DEFAULT 'pendiente'
                            CHECK (estado IN ('pendiente', 'enviado', 'rechazado')),
                        motivo_rechazo       TEXT,
                        creado_en            TEXT NOT NULL,
                        actualizado_en       TEXT NOT NULL
                    );
                    INSERT INTO cola_gastos
                        (clave_idempotencia, datos, estado, creado_en, actualizado_en)
                        VALUES ('clave-1', '{\"monto\":\"20.00\"}', 'pendiente',
                                '2026-11-20T08:00:00Z', '2026-11-20T08:00:00Z');

                    CREATE TABLE sync_libro_lotes_leidos (
                        lote_id   TEXT PRIMARY KEY,
                        leido_en  TEXT NOT NULL
                    );
                    INSERT INTO sync_libro_lotes_leidos (lote_id, leido_en)
                        VALUES ('lote-1', '2026-11-20T08:00:00Z');

                    CREATE TABLE sync_libro_eventos_enviados (
                        evento_id   TEXT PRIMARY KEY,
                        enviado_en  TEXT NOT NULL
                    );

                    CREATE TABLE sync_libro_destino (
                        id       INTEGER PRIMARY KEY CHECK (id = 1),
                        tipo     TEXT NOT NULL CHECK (tipo IN ('git', 'carpeta')),
                        destino  TEXT NOT NULL
                    );

                    CREATE TABLE sync_libro_estado (
                        id                     INTEGER PRIMARY KEY CHECK (id = 1),
                        ultima_sincronizacion  TEXT
                    );
                    INSERT INTO sync_libro_estado (id, ultima_sincronizacion)
                        VALUES (1, NULL);
                    ",
                )
                .expect("no se pudo crear el esquema v4");

            let mut eventos = Vec::new();
            for (id, tipo, datos, cuenta_id, origen_id) in [
                (
                    "ev-cuenta",
                    "CuentaCreada",
                    r#"{"cuenta_id":"c-1","nombre":"Efectivo","tipo":"efectivo","moneda":"USD","saldo_inicial":"100.00"}"#,
                    Some("c-1"),
                    None,
                ),
                (
                    "ev-mov",
                    "MovimientoRegistrado",
                    r#"{"movimiento_id":"ev-mov","cuenta_id":"c-1","tipo":"gasto","monto":"20.00","fecha":"2026-11-10","categoria_id":"cat-comida"}"#,
                    Some("c-1"),
                    None,
                ),
                (
                    "ev-tasa",
                    "TasaRegistrada",
                    r#"{"tasa_id":"t-1","origen":"USD","destino":"VES","valor":"36.50","fecha":"2026-11-10","fuente":"BCV"}"#,
                    None,
                    None,
                ),
                (
                    "ev-grupo",
                    "GastoDeGrupoAplicado",
                    r#"{"origen_id":"origen-1","cuenta_id":"c-1","grupo_id":"g-1","grupo_nombre":"Viaje","gasto_id":"gasto-1","concepto":"Hotel","monto":"33.33","fecha":"2026-11-15","con_residuo":false}"#,
                    Some("c-1"),
                    Some("origen-1"),
                ),
            ] {
                conexion
                    .execute(
                        "INSERT INTO eventos (id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![id, tipo, "2026-11-10T08:00:00Z", "dispositivo-viejo", datos, cuenta_id, origen_id],
                    )
                    .expect("no se pudo insertar el evento viejo");
                eventos.push(EventoAlmacenado {
                    id: id.to_string(),
                    tipo: tipo.to_string(),
                    registrado_en: "2026-11-10T08:00:00Z".to_string(),
                    dispositivo: "dispositivo-viejo".to_string(),
                    datos: datos.to_string(),
                    cuenta_id: cuenta_id.map(str::to_string),
                    origen_id: origen_id.map(str::to_string),
                });
            }

            conexion
                .pragma_update(None, "user_version", 4_i64)
                .expect("no se pudo fijar user_version");

            eventos
        };

        let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir y migrar");

        // Los eventos quedan exactamente iguales, byte a byte.
        let mut migrados = almacen.listar().expect("no se pudo listar");
        migrados.sort_by(|a, b| a.id.cmp(&b.id));
        let mut esperados = eventos_viejos;
        esperados.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(migrados, esperados);

        // Los datos de sincronización de la Entrega 7/8 tampoco se tocaron.
        assert_eq!(almacen.cursor().expect("no se pudo leer el cursor"), 12);
        assert_eq!(
            almacen
                .cuenta_de_grupo("g-1")
                .expect("no se pudo leer la cuenta"),
            Some("c-1".to_string())
        );
        assert!(almacen.lote_ya_leido("lote-1").expect("no se pudo leer"));

        // Las columnas e índices nuevos ya funcionan sobre los datos migrados.
        let gastos_comida = almacen
            .gastos_de_categorias_en_mes(&["cat-comida".to_string()], "2026-11")
            .expect("no se pudo consultar tras migrar");
        assert_eq!(gastos_comida.len(), 1);
        assert_eq!(gastos_comida[0].id, "ev-mov");

        // categoria_id en cuenta_por_grupo existe y empieza en None.
        assert_eq!(
            almacen.categoria_de_grupo("g-1").expect("no se pudo leer"),
            None
        );
    }

    // ------------------------------------------------------------------
    // Entrega 10, Fase 4: además de que los eventos sobrevivan byte a
    // byte (ya lo cubre la prueba de arriba), esta prueba parte de una
    // base en la versión de esquema de la Entrega 8 (v4, como la de
    // arriba) pero con categorías, un presupuesto y un ajuste —
    // combinación que ninguna prueba anterior cubre — y compara los
    // CÁLCULOS de negocio (saldo de cuenta, avance del presupuesto) de
    // antes y después de migrar, no solo los eventos crudos.
    //
    // "Antes de migrar" se calcula insertando los mismos eventos, tal
    // cual, en un almacén en memoria ya en la última versión (no se
    // puede abrir el archivo viejo sin que `abrir()` lo migre: así se
    // obtiene un resultado de referencia independiente de la migración).
    // ------------------------------------------------------------------

    #[test]
    fn migrar_una_base_de_entrega_8_no_cambia_saldos_ni_avance_de_presupuesto() {
        use aplicacion::casos_uso::{ConsultarAvancePresupuestario, DetalleCuenta};

        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("entrega8-con-categorias.db");

        let eventos: Vec<EventoAlmacenado> = vec![
            EventoAlmacenado {
                id: "ev-cuenta".to_string(),
                tipo: "CuentaCreada".to_string(),
                registrado_en: "2026-10-01T08:00:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"cuenta_id":"c-1","nombre":"Efectivo","tipo":"efectivo","moneda":"VES","saldo_inicial":"1000.00"}"#.to_string(),
                cuenta_id: Some("c-1".to_string()),
                origen_id: None,
            },
            EventoAlmacenado {
                id: "ev-subcategoria".to_string(),
                tipo: "CategoriaCreada".to_string(),
                registrado_en: "2026-10-01T08:05:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"categoria_id":"sub-1","nombre":"Mercado","tipo":"gasto","padre_id":"cat-alimentacion"}"#.to_string(),
                cuenta_id: None,
                origen_id: None,
            },
            EventoAlmacenado {
                id: "ev-presupuesto".to_string(),
                tipo: "PresupuestoDefinido".to_string(),
                registrado_en: "2026-10-01T08:06:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"categoria_id":"cat-alimentacion","limite":"500.00","moneda":"VES","umbral":"0.8","desde_mes":"2026-11"}"#.to_string(),
                cuenta_id: None,
                origen_id: None,
            },
            EventoAlmacenado {
                id: "ev-mov".to_string(),
                tipo: "MovimientoRegistrado".to_string(),
                registrado_en: "2026-11-10T08:00:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"movimiento_id":"ev-mov","cuenta_id":"c-1","tipo":"gasto","monto":"200.00","fecha":"2026-11-10","categoria_id":"sub-1"}"#.to_string(),
                cuenta_id: Some("c-1".to_string()),
                origen_id: None,
            },
            EventoAlmacenado {
                id: "ev-ingreso".to_string(),
                tipo: "MovimientoRegistrado".to_string(),
                registrado_en: "2026-11-11T08:00:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"movimiento_id":"ev-ingreso","cuenta_id":"c-1","tipo":"ingreso","monto":"1500.00","fecha":"2026-11-11","categoria_id":"cat-salario"}"#.to_string(),
                cuenta_id: Some("c-1".to_string()),
                origen_id: None,
            },
            EventoAlmacenado {
                id: "ev-ajuste".to_string(),
                tipo: "MovimientoCorregido".to_string(),
                registrado_en: "2026-11-12T08:00:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"ajuste_id":"ev-ajuste","cuenta_id":"c-1","movimiento_id":"ev-mov","monto_correcto":"250.00","diferencia":"50.00","fecha":"2026-11-10"}"#.to_string(),
                cuenta_id: Some("c-1".to_string()),
                origen_id: None,
            },
            EventoAlmacenado {
                id: "ev-tasa".to_string(),
                tipo: "TasaRegistrada".to_string(),
                registrado_en: "2026-11-01T08:00:00Z".to_string(),
                dispositivo: "dispositivo-viejo".to_string(),
                datos: r#"{"tasa_id":"t-1","origen":"USD","destino":"VES","valor":"36.50","fecha":"2026-11-01","fuente":"BCV"}"#.to_string(),
                cuenta_id: None,
                origen_id: None,
            },
        ];

        // --- Referencia: los mismos eventos, insertados tal cual en un
        // almacén en memoria que ya nace en la última versión. ---
        let referencia = AlmacenEventosSqlite::en_memoria().expect("almacén de referencia");
        for evento in &eventos {
            referencia
                .insertar(evento)
                .expect("insertar en la referencia");
        }
        let saldo_referencia = DetalleCuenta::nuevo(&referencia)
            .ejecutar("c-1")
            .expect("saldo de referencia");
        let avance_referencia = ConsultarAvancePresupuestario::nuevo(&referencia)
            .ejecutar("2026-11", None)
            .expect("avance de referencia");

        // --- La base "vieja": mismo esquema v4 que la prueba de arriba,
        // con los mismos eventos insertados a mano por SQL directo. ---
        {
            let conexion = Connection::open(&ruta).expect("no se pudo crear la base vieja");
            conexion
                .execute_batch(
                    "CREATE TABLE eventos (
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
                    CREATE INDEX idx_eventos_orden ON eventos(registrado_en, dispositivo, id);

                    CREATE TABLE estado_sincronizacion (
                        id                     INTEGER PRIMARY KEY CHECK (id = 1),
                        cursor                 INTEGER NOT NULL DEFAULT 0,
                        ultima_sincronizacion  TEXT
                    );
                    INSERT INTO estado_sincronizacion (id, cursor, ultima_sincronizacion)
                        VALUES (1, 3, '2026-11-20T08:00:00Z');

                    CREATE TABLE cuenta_por_grupo (
                        grupo_id   TEXT PRIMARY KEY,
                        cuenta_id  TEXT NOT NULL
                    );
                    INSERT INTO cuenta_por_grupo (grupo_id, cuenta_id) VALUES ('g-1', 'c-1');

                    CREATE TABLE pendientes_de_aplicar (
                        origen_id  TEXT PRIMARY KEY,
                        grupo_id   TEXT NOT NULL,
                        datos      TEXT NOT NULL,
                        llegada    TEXT NOT NULL
                    );

                    CREATE TABLE cola_gastos (
                        orden                INTEGER PRIMARY KEY AUTOINCREMENT,
                        clave_idempotencia   TEXT NOT NULL UNIQUE,
                        datos                TEXT NOT NULL,
                        estado               TEXT NOT NULL DEFAULT 'pendiente'
                            CHECK (estado IN ('pendiente', 'enviado', 'rechazado')),
                        motivo_rechazo       TEXT,
                        creado_en            TEXT NOT NULL,
                        actualizado_en       TEXT NOT NULL
                    );

                    CREATE TABLE sync_libro_lotes_leidos (
                        lote_id   TEXT PRIMARY KEY,
                        leido_en  TEXT NOT NULL
                    );

                    CREATE TABLE sync_libro_eventos_enviados (
                        evento_id   TEXT PRIMARY KEY,
                        enviado_en  TEXT NOT NULL
                    );

                    CREATE TABLE sync_libro_destino (
                        id       INTEGER PRIMARY KEY CHECK (id = 1),
                        tipo     TEXT NOT NULL CHECK (tipo IN ('git', 'carpeta')),
                        destino  TEXT NOT NULL
                    );

                    CREATE TABLE sync_libro_estado (
                        id                     INTEGER PRIMARY KEY CHECK (id = 1),
                        ultima_sincronizacion  TEXT
                    );
                    INSERT INTO sync_libro_estado (id, ultima_sincronizacion) VALUES (1, NULL);",
                )
                .expect("no se pudo crear el esquema v4");
            for evento in &eventos {
                conexion
                    .execute(
                        "INSERT INTO eventos (id, tipo, registrado_en, dispositivo, datos, cuenta_id, origen_id)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            evento.id,
                            evento.tipo,
                            evento.registrado_en,
                            evento.dispositivo,
                            evento.datos,
                            evento.cuenta_id,
                            evento.origen_id
                        ],
                    )
                    .expect("no se pudo insertar el evento viejo");
            }
            conexion
                .pragma_update(None, "user_version", 4_i64)
                .expect("no se pudo fijar user_version");
        }

        // --- Migrar (abrir con el código actual) y comparar. ---
        let migrada = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir y migrar");

        let mut migrados = migrada.listar().expect("no se pudo listar");
        migrados.sort_by(|a, b| a.id.cmp(&b.id));
        let mut esperados = eventos;
        esperados.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            migrados, esperados,
            "los eventos deben sobrevivir byte a byte"
        );

        let saldo_migrado = DetalleCuenta::nuevo(&migrada)
            .ejecutar("c-1")
            .expect("saldo tras migrar");
        assert_eq!(
            saldo_migrado, saldo_referencia,
            "el saldo calculado no debe cambiar al migrar"
        );

        let avance_migrado = ConsultarAvancePresupuestario::nuevo(&migrada)
            .ejecutar("2026-11", None)
            .expect("avance tras migrar");
        assert_eq!(
            avance_migrado, avance_referencia,
            "el avance del presupuesto no debe cambiar al migrar"
        );

        // El ajuste sí se refleja en el saldo: 1000 - 200 (gasto original)
        // + 1500 (ingreso) + 50 (diferencia del ajuste) = 2350.
        assert_eq!(saldo_migrado.saldo_actual, "2350.00");

        drop(migrada);

        // Simula reabrir la app después del upgrade (otra vez con el
        // código actual, sobre el mismo directorio ya migrado): no debe
        // fallar ni cambiar nada, ni los eventos ni los cálculos.
        let reabierta = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo reabrir");
        let mut migrados_otra_vez = reabierta.listar().expect("no se pudo listar");
        migrados_otra_vez.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(migrados_otra_vez, esperados);
        assert_eq!(
            DetalleCuenta::nuevo(&reabierta)
                .ejecutar("c-1")
                .expect("saldo al reabrir"),
            saldo_referencia
        );
    }

    // ------------------------------------------------------------------
    // Banco de 50.000 movimientos (Entrega 9, Fase 2).
    //
    // No corre en `cargo test` normal: es `#[ignore]` porque tarda. Se
    // ejecuta a mano con:
    //   cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000
    //
    // Solo mide las consultas de infraestructura que acaban de agregarse
    // (lectura "cruda"); el avance del mes, el informe anual y la
    // sugerencia de categoría en sí todavía no existen (son de Jose y de
    // Rojas), así que esto es una cota inferior de lo que van a tardar,
    // no la medición final de esas funciones.
    // ------------------------------------------------------------------

    /// Generador pseudoaleatorio determinista (semilla fija): el mismo
    /// banco de datos sale igual en cualquier máquina, sin depender de un
    /// crate externo solo para esta prueba.
    fn lcg_siguiente(estado: &mut u64) -> u64 {
        *estado = estado
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        *estado
    }

    #[test]
    #[ignore]
    fn banco_de_50_000_movimientos_rinde_bien() {
        use std::time::Instant;

        const N: usize = 50_000;
        const CATEGORIAS: [&str; 20] = [
            "cat-0", "cat-1", "cat-2", "cat-3", "cat-4", "cat-5", "cat-6", "cat-7", "cat-8",
            "cat-9", "cat-10", "cat-11", "cat-12", "cat-13", "cat-14", "cat-15", "cat-16",
            "cat-17", "cat-18", "cat-19",
        ];
        const CUENTAS: [&str; 5] = ["cuenta-0", "cuenta-1", "cuenta-2", "cuenta-3", "cuenta-4"];
        const NOTAS: [&str; 5] = ["almuerzo", "supermercado", "taxi", "cine", "reparacion"];

        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("banco.db");
        let almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir el almacén");

        let mut estado: u64 = 42;
        let fecha_base = chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();

        let inicio_carga = Instant::now();
        almacen
            .conexion
            .execute_batch("BEGIN")
            .expect("no se pudo abrir la transacción de carga");
        for i in 0..N {
            let r1 = lcg_siguiente(&mut estado);
            let r2 = lcg_siguiente(&mut estado);
            let r3 = lcg_siguiente(&mut estado);
            let r4 = lcg_siguiente(&mut estado);

            let categoria = CATEGORIAS[(r1 as usize) % CATEGORIAS.len()];
            let cuenta = CUENTAS[(r2 as usize) % CUENTAS.len()];
            let dia_offset = (r3 % 730) as i64;
            let fecha = fecha_base + chrono::Duration::days(dia_offset);
            let es_gasto = (r4 % 10) < 8;
            let tipo_mov = if es_gasto { "gasto" } else { "ingreso" };
            let nota = if es_gasto && (r4 % 10) < 3 {
                Some(NOTAS[((r4 / 10) as usize) % NOTAS.len()])
            } else {
                None
            };

            let evento = evento_movimiento(
                &format!("m-{i}"),
                cuenta,
                categoria,
                tipo_mov,
                &fecha.format("%Y-%m-%d").to_string(),
                nota,
            );
            almacen.insertar(&evento).expect("no se pudo insertar");
        }
        almacen
            .conexion
            .execute_batch("COMMIT")
            .expect("no se pudo cerrar la transacción de carga");
        let duracion_carga = inicio_carga.elapsed();
        println!("Carga de {N} movimientos: {duracion_carga:?}");

        // 1. Historial de la sugerencia: gastos con nota no vacía.
        let inicio = Instant::now();
        let historial = almacen
            .historial_de_notas_de_gastos()
            .expect("no se pudo consultar el historial");
        let duracion = inicio.elapsed();
        println!(
            "Historial de notas ({} filas de {N}): {duracion:?}",
            historial.len()
        );
        assert!(
            duracion.as_millis() < 200,
            "el historial de la sugerencia tardó {duracion:?}, se esperaba menos de 200ms"
        );

        // 2. Avance del mes: una categoría y tres "subcategorías".
        let grupo = vec![
            "cat-0".to_string(),
            "cat-1".to_string(),
            "cat-2".to_string(),
            "cat-3".to_string(),
        ];
        let inicio = Instant::now();
        let avance = almacen
            .gastos_de_categorias_en_mes(&grupo, "2024-06")
            .expect("no se pudo consultar el avance del mes");
        let duracion = inicio.elapsed();
        println!("Avance del mes ({} filas): {duracion:?}", avance.len());
        assert!(
            duracion.as_millis() < 200,
            "el avance del mes tardó {duracion:?}, se esperaba menos de 200ms"
        );

        // 3. Informe anual de gasto por categoría: una consulta por cada
        // una de las 20 categorías sobre un año completo.
        let inicio = Instant::now();
        let mut total_informe = 0usize;
        for categoria in CATEGORIAS {
            let filas = almacen
                .gastos_de_categoria_en_rango_de_meses(categoria, "2024-01", "2024-12")
                .expect("no se pudo consultar el informe anual");
            total_informe += filas.len();
        }
        let duracion = inicio.elapsed();
        println!(
            "Informe anual ({total_informe} filas en {} categorías): {duracion:?}",
            CATEGORIAS.len()
        );
        assert!(
            duracion.as_millis() < 1000,
            "el informe anual tardó {duracion:?}, se esperaba menos de 1s"
        );

        // 4. Estado de cuenta: todos los movimientos de una cuenta en los
        // dos años del banco (alimenta el cálculo de saldo).
        let inicio = Instant::now();
        let movimientos_cuenta = almacen
            .movimientos_de_cuenta_en_rango("cuenta-0", "2024-01-01", "2025-12-31")
            .expect("no se pudo consultar el estado de cuenta");
        let duracion = inicio.elapsed();
        println!(
            "Estado de cuenta ({} filas): {duracion:?}",
            movimientos_cuenta.len()
        );
        assert!(
            duracion.as_millis() < 200,
            "el estado de cuenta tardó {duracion:?}, se esperaba menos de 200ms"
        );

        println!(
            "Nota: esto mide solo las consultas de infraestructura (lectura cruda). \
             El avance del mes, el informe anual y la sugerencia de categoría en sí \
             todavía no existen (son de Jose y de Rojas): esto es una cota inferior, \
             no la medición final de esas funciones."
        );
    }

    // ------------------------------------------------------------------
    // Entrega 10: banco de 50.000 movimientos, pero midiendo los
    // INFORMES reales de `aplicacion` (no solo la lectura cruda de
    // infraestructura, como el banco de la Entrega 9 arriba).
    //
    // De los tres informes que pide la Entrega 10:
    // - Gasto por categoría de un año (con subcategorías y límites):
    //   existe (`ConsultarAvancePresupuestario::ejecutar_rango`, de
    //   Jose) y se mide de verdad.
    // - Patrimonio anual (composición + evolución de 12 meses en un solo
    //   recorrido): NO existe todavía. Solo hay una consulta de un solo
    //   día (`ConsultarPatrimonio::ejecutar`); aquí se mide llamándola 12
    //   veces como cota superior ingenua (12 recorridos completos, no
    //   uno), nunca como la medición final de la función que falta.
    // - Evolución mensual de ingresos/gastos/neto de un año: NO existe
    //   ni siquiera como función de `aplicacion`. Aquí se mide solo la
    //   lectura cruda de eventos + una agregación manual en esta misma
    //   prueba, como cota inferior de lo que tardaría leer los datos
    //   (sin conversión de moneda ni el resto de las reglas de negocio).
    //
    // No corre en `cargo test` normal (es `#[ignore]`, tarda). Se ejecuta
    // a mano con:
    //   cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000_movimientos_informes
    // ------------------------------------------------------------------

    /// Corre `accion` tres veces y devuelve las duraciones ordenadas
    /// (mínima, mediana, máxima).
    fn tres_corridas(mut accion: impl FnMut() -> std::time::Duration) -> [std::time::Duration; 3] {
        let mut veces = [accion(), accion(), accion()];
        veces.sort();
        veces
    }

    #[test]
    #[ignore]
    fn banco_de_50_000_movimientos_informes_anuales_entrega_10() {
        use std::time::Instant;

        use aplicacion::casos_uso::{
            CambiarMonedaBase, ConsultarAvancePresupuestario, ConsultarPatrimonio, CrearCategoria,
            CrearCuenta, DefinirPresupuesto, DetalleCuenta, RegistrarTasa, SolicitudCrearCategoria,
            SolicitudCrearCuenta, SolicitudDefinirPresupuesto, SolicitudRegistrarTasa,
        };
        use aplicacion::fakes::{GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso};
        use chrono::Datelike;

        const N: usize = 50_000;
        const MESES_ATRAS: u32 = 15;
        // 1-based, contando desde el más antiguo: ese mes se queda sin
        // tasa EUR->VES a propósito (ver Fase 2, mismo criterio).
        const MES_SIN_TASA_EUR: u32 = 7;
        // Fija (no la fecha real del sistema): así el banco es
        // exactamente reproducible en cualquier máquina.
        const HOY_TEXTO: &str = "2026-12-05";

        let directorio = tempdir().expect("no se pudo crear directorio temporal");
        let ruta = directorio.path().join("banco_informes.db");
        let mut almacen = AlmacenEventosSqlite::abrir(&ruta).expect("no se pudo abrir el almacén");

        let hoy = chrono::NaiveDate::parse_from_str(HOY_TEXTO, "%Y-%m-%d").unwrap();
        let reloj = RelojFalso::nuevo(format!("{HOY_TEXTO}T12:00:00Z"));
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-banco");
        let ids: Vec<String> = (1..=2_000).map(|i| format!("banco-{i:06}")).collect();
        let generador_ids = GeneradorIdsFalso::nuevo(ids);

        // --- Preparación: cuentas, subcategorías, tasas, un presupuesto ---

        CambiarMonedaBase::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar("VES")
            .expect("cambiar moneda base");

        let crear_cuenta =
            |almacen: &mut AlmacenEventosSqlite, nombre: &str, tipo: &str, moneda: &str| {
                CrearCuenta::nuevo(almacen, &reloj, &generador_ids, &dispositivo)
                    .ejecutar(SolicitudCrearCuenta {
                        nombre: nombre.to_string(),
                        tipo: tipo.to_string(),
                        moneda: moneda.to_string(),
                        saldo_inicial: "1000.00".to_string(),
                    })
                    .expect("crear cuenta")
                    .id()
                    .valor()
                    .to_string()
            };
        let cuenta_efectivo_ves = crear_cuenta(&mut almacen, "Efectivo VES", "efectivo", "VES");
        let cuenta_banco_ves = crear_cuenta(&mut almacen, "Banco VES", "banco", "VES");
        let cuenta_usd = crear_cuenta(&mut almacen, "Ahorros USD", "banco", "USD");
        let cuenta_usdt = crear_cuenta(&mut almacen, "Billetera USDT", "billetera", "USDT");
        let cuenta_eur = crear_cuenta(&mut almacen, "Ahorros EUR", "banco", "EUR");
        let cuentas = [
            cuenta_efectivo_ves,
            cuenta_banco_ves,
            cuenta_usd,
            cuenta_usdt,
            cuenta_eur,
        ];

        let crear_subcategoria = |almacen: &mut AlmacenEventosSqlite, nombre: &str| {
            CrearCategoria::nuevo(almacen, &reloj, &generador_ids, &dispositivo)
                .ejecutar(SolicitudCrearCategoria {
                    nombre: nombre.to_string(),
                    tipo: "gasto".to_string(),
                    padre_id: Some("cat-alimentacion".to_string()),
                })
                .expect("crear subcategoría")
                .id()
                .valor()
                .to_string()
        };
        let cat_mercado = crear_subcategoria(&mut almacen, "Mercado");
        let cat_restaurantes = crear_subcategoria(&mut almacen, "Restaurantes");
        let cat_delivery = crear_subcategoria(&mut almacen, "Delivery");
        let categorias_gasto = [
            cat_mercado,
            cat_restaurantes,
            cat_delivery,
            "cat-transporte".to_string(),
            "cat-salud".to_string(),
            "cat-servicios".to_string(),
            "cat-entretenimiento".to_string(),
            "cat-otros-gastos".to_string(),
        ];

        let inicio_ventana = hoy
            .checked_sub_months(chrono::Months::new(MESES_ATRAS))
            .unwrap();
        for indice in 0..MESES_ATRAS {
            let numero_mes = indice + 1;
            let mes = inicio_ventana
                .checked_add_months(chrono::Months::new(indice))
                .unwrap();
            let fecha_tasa = chrono::NaiveDate::from_ymd_opt(mes.year(), mes.month(), 1)
                .unwrap()
                .format("%Y-%m-%d")
                .to_string();
            let factor = 1.03_f64.powi(indice as i32);

            RegistrarTasa::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
                .ejecutar(SolicitudRegistrarTasa {
                    origen: "USD".to_string(),
                    destino: "VES".to_string(),
                    valor: format!("{:.2}", 36.50 * factor),
                    fecha: fecha_tasa.clone(),
                    fuente: "BCV".to_string(),
                })
                .expect("registrar tasa USD->VES");
            RegistrarTasa::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
                .ejecutar(SolicitudRegistrarTasa {
                    origen: "USDT".to_string(),
                    destino: "VES".to_string(),
                    valor: format!("{:.2}", 36.57 * factor),
                    fecha: fecha_tasa.clone(),
                    fuente: "Binance".to_string(),
                })
                .expect("registrar tasa USDT->VES");
            if numero_mes != MES_SIN_TASA_EUR {
                RegistrarTasa::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
                    .ejecutar(SolicitudRegistrarTasa {
                        origen: "EUR".to_string(),
                        destino: "VES".to_string(),
                        valor: format!("{:.2}", 39.00 * factor),
                        fecha: fecha_tasa,
                        fuente: "BCV".to_string(),
                    })
                    .expect("registrar tasa EUR->VES");
            }
        }

        let mes_actual = format!("{:04}-{:02}", hoy.year(), hoy.month());
        DefinirPresupuesto::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudDefinirPresupuesto {
                categoria_id: "cat-alimentacion".to_string(),
                limite: "2000.00".to_string(),
                umbral: Some("0.8".to_string()),
                desde_mes: Some(mes_actual.clone()),
            })
            .expect("definir presupuesto de Alimentación");

        // --- Carga masiva: 50.000 movimientos, insertados directo (sin
        // pasar por el caso de uso) para que cargar el banco no sea en sí
        // mismo el cuello de botella que estamos midiendo. ---

        let mut estado: u64 = 7;
        let inicio_carga = Instant::now();
        almacen
            .conexion
            .execute_batch("BEGIN")
            .expect("no se pudo abrir la transacción de carga");
        for i in 0..N {
            let r1 = lcg_siguiente(&mut estado);
            let r2 = lcg_siguiente(&mut estado);
            let r3 = lcg_siguiente(&mut estado);
            let r4 = lcg_siguiente(&mut estado);

            let cuenta = &cuentas[(r1 as usize) % cuentas.len()];
            let es_ingreso = (r4 % 100) < 15;
            let (categoria, tipo_mov): (&str, &str) = if es_ingreso {
                ("cat-salario", "ingreso")
            } else {
                (
                    categorias_gasto[(r2 as usize) % categorias_gasto.len()].as_str(),
                    "gasto",
                )
            };
            let dia_offset = (r3 % (MESES_ATRAS as u64 * 30)) as i64;
            let fecha = inicio_ventana + chrono::Duration::days(dia_offset);
            let evento = evento_movimiento(
                &format!("mov-{i}"),
                cuenta,
                categoria,
                tipo_mov,
                &fecha.format("%Y-%m-%d").to_string(),
                None,
            );
            almacen.insertar(&evento).expect("no se pudo insertar");
        }
        almacen
            .conexion
            .execute_batch("COMMIT")
            .expect("no se pudo cerrar la transacción de carga");
        println!("Carga de {N} movimientos: {:?}", inicio_carga.elapsed());

        // --- 1. Gasto por categoría, informe anual (existe de verdad) ---

        let desde_anual = inicio_ventana.format("%Y-%m-%d").to_string();
        let hasta_anual = hoy.format("%Y-%m-%d").to_string();
        let duraciones = tres_corridas(|| {
            let inicio = Instant::now();
            ConsultarAvancePresupuestario::nuevo(&almacen)
                .ejecutar_rango(&desde_anual, &hasta_anual, None)
                .expect("informe anual de gasto por categoría");
            inicio.elapsed()
        });
        println!(
            "Gasto por categoría, informe de {desde_anual} a {hasta_anual} \
             (~{MESES_ATRAS} meses, con subcategorías): min {:?} / mediana {:?} / max {:?}",
            duraciones[0], duraciones[1], duraciones[2]
        );
        assert!(
            duraciones[2].as_secs_f64() < 1.0,
            "el informe anual de gasto por categoría tardó {:?}, se esperaba menos de 1s",
            duraciones[2]
        );

        // Variante de un solo mes, para ejercitar los límites del
        // presupuesto (`ejecutar_rango` solo los adjunta si el rango cae
        // dentro de un mismo mes: ver consultar_avance_presupuestario.rs).
        let desde_mes_actual = format!("{mes_actual}-01");
        let duraciones_mes = tres_corridas(|| {
            let inicio = Instant::now();
            let informe = ConsultarAvancePresupuestario::nuevo(&almacen)
                .ejecutar_rango(&desde_mes_actual, &hasta_anual, None)
                .expect("informe del mes con límites");
            assert!(
                !informe.presupuestos.is_empty(),
                "se esperaba que el informe del mes actual incluyera el presupuesto definido"
            );
            inicio.elapsed()
        });
        println!(
            "Gasto por categoría, informe de un mes con límites ({mes_actual}): \
             min {:?} / mediana {:?} / max {:?}",
            duraciones_mes[0], duraciones_mes[1], duraciones_mes[2]
        );

        // --- 2. Patrimonio: NO existe la evolución de 12 meses en un solo
        // recorrido (es de Jose). Cota superior ingenua: 12 llamadas a la
        // consulta de un solo día, una por cada fin de mes. ---

        // Los 12 fines de mes de los últimos 12 meses YA TERMINADOS (no el
        // mes en curso: su "fin de mes" todavía es una fecha futura, y
        // ConsultarPatrimonio rechaza consultar el patrimonio a futuro).
        let fines_de_mes: Vec<String> = (1..=12)
            .map(|i| {
                let mes = hoy.checked_sub_months(chrono::Months::new(i)).unwrap();
                let siguiente = chrono::NaiveDate::from_ymd_opt(mes.year(), mes.month(), 1)
                    .unwrap()
                    .checked_add_months(chrono::Months::new(1))
                    .unwrap();
                (siguiente - chrono::Duration::days(1))
                    .format("%Y-%m-%d")
                    .to_string()
            })
            .collect();
        let duraciones_patrimonio = tres_corridas(|| {
            let inicio = Instant::now();
            for fecha in &fines_de_mes {
                ConsultarPatrimonio::nuevo(&almacen, &reloj)
                    .ejecutar(fecha)
                    .expect("consulta de patrimonio de un día");
            }
            inicio.elapsed()
        });
        println!(
            "Patrimonio, 12 llamadas de un solo día (NO es la función final, \
             la de Jose debe recorrer una sola vez): \
             min {:?} / mediana {:?} / max {:?}",
            duraciones_patrimonio[0], duraciones_patrimonio[1], duraciones_patrimonio[2]
        );
        println!(
            "Falta (Jose): una función que calcule composición + evolución de 12 \
             meses de patrimonio en un solo recorrido de eventos, con una firma \
             parecida a ConsultarPatrimonio::ejecutar pero recibiendo el mes final \
             y devolviendo un resultado por cada uno de los 12 meses."
        );

        // --- 3. Evolución mensual de ingresos/gastos/neto: no existe ni
        // como función de aplicacion. Solo se mide la lectura cruda +
        // una agregación manual aquí mismo, como piso de lo que tardaría
        // leer los datos (sin conversión de moneda ni reglas de negocio). ---

        let duracion_evolucion = {
            let inicio = Instant::now();
            let eventos = AlmacenEventosSqlite::listar(&almacen).expect("listar eventos crudos");
            let mut por_mes: std::collections::BTreeMap<String, (i64, i64)> =
                std::collections::BTreeMap::new();
            for evento in &eventos {
                if evento.tipo != "MovimientoRegistrado" {
                    continue;
                }
                let mes = &evento.registrado_en[..7];
                let es_ingreso = evento.datos.contains("\"ingreso\"");
                let entrada = por_mes.entry(mes.to_string()).or_default();
                if es_ingreso {
                    entrada.0 += 1;
                } else {
                    entrada.1 += 1;
                }
            }
            let duracion = inicio.elapsed();
            println!(
                "Evolución mensual, SOLO lectura cruda + conteo en esta prueba \
                 (NO es la función final: falta convertir a la moneda base y \
                 calcular montos, no solo contar) sobre {} meses: {duracion:?}",
                por_mes.len()
            );
            duracion
        };
        println!(
            "Falta (Jose): una función de aplicacion que, en un solo recorrido, \
             devuelva ingreso/gasto/neto por mes de un año en la moneda base \
             (con el mismo manejo de tasa faltante que ya tiene \
             ConsultarAvancePresupuestario)."
        );
        let _ = duracion_evolucion;

        // --- 4. Saldo de cuenta, de referencia (existe) ---

        let duraciones_saldo = tres_corridas(|| {
            let inicio = Instant::now();
            DetalleCuenta::nuevo(&almacen)
                .ejecutar(&cuentas[0])
                .expect("detalle de cuenta");
            inicio.elapsed()
        });
        println!(
            "Saldo de cuenta (referencia): min {:?} / mediana {:?} / max {:?}",
            duraciones_saldo[0], duraciones_saldo[1], duraciones_saldo[2]
        );

        // --- 5. Uso de índices: los tres informes de arriba leen con
        // AlmacenEventos::listar(), que NO filtra en SQL (lee la tabla
        // completa) y solo se beneficia del índice de orden
        // (idx_eventos_orden, Entrega 8) para evitar un sort aparte. Los
        // índices parciales de categorías/presupuestos de la Entrega 9
        // (idx_eventos_gastos_categoria_mes y similares) hoy NO los usa
        // ningún informe de aplicacion: solo los usan los métodos de
        // lectura indexada de AlmacenEventosSqlite (historial_de_notas_*,
        // gastos_de_categoria_en_rango_de_meses, etc.), que todavía no
        // están conectados a ningún caso de uso. Se documenta así en vez
        // de simular que se usan. ---

        let plan: String = almacen
            .conexion
            .prepare(
                "EXPLAIN QUERY PLAN SELECT id, tipo, registrado_en, dispositivo, datos, \
                 cuenta_id, origen_id FROM eventos \
                 ORDER BY registrado_en ASC, dispositivo ASC, id ASC",
            )
            .unwrap()
            .query_map([], |fila| fila.get::<_, String>(3))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
            .join(" | ");
        println!("Plan de listar() (la consulta que usan los tres informes): {plan}");
        assert!(
            plan.contains("idx_eventos_orden"),
            "listar() debería evitar un sort aparte usando idx_eventos_orden; plan: {plan}"
        );
        println!(
            "Nota: listar() no tiene WHERE (lee todo), así que no hay más índices que \
             verificar en esta consulta en particular; los índices de categorías y \
             presupuestos de la Entrega 9 están listos pero sin usar todavía por \
             ningún informe de aplicacion (ver docs/deuda-tecnica.md)."
        );
    }
}
