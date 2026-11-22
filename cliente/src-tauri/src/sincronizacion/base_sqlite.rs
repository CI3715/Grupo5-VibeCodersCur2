//! Acceso directo a las tablas de sincronización que Seijas dejó en la
//! versión 3 del esquema: `cola_gastos` y `estado_sincronizacion`.
//!
//! No hay puerto para ellas en `aplicacion` (Gabriel lo dejó a quien
//! orquesta), así que este adaptador abre su propia conexión al mismo
//! archivo `cuentas-claras.db`. El esquema ya lo creó y migró
//! `AlmacenEventosSqlite::abrir`, que se llama antes. Esta conexión nunca
//! toca `eventos` ni `pendientes_de_aplicar`: eso pasa siempre por
//! `AlmacenEventos::aplicar_lote_de_cambios`, que es la operación atómica.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Value, json};

/// Si la otra conexión está escribiendo (un lote, por ejemplo), se espera en
/// vez de fallar con "database is locked".
const ESPERA_SI_OCUPADA: Duration = Duration::from_secs(5);

/// Estado de un gasto en la cola. Coincide con el CHECK de la tabla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EstadoEnCola {
    Pendiente,
    Enviado,
    Rechazado,
}

impl EstadoEnCola {
    fn desde_texto(texto: &str) -> Self {
        match texto {
            "enviado" => Self::Enviado,
            "rechazado" => Self::Rechazado,
            _ => Self::Pendiente,
        }
    }
}

/// Un gasto de grupo en la cola. `cuerpo` es exactamente lo que se envía en
/// `POST /grupos/{grupo_id}/gastos` (concepto, monto, fecha, pagador, regla).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GastoEnCola {
    pub orden: i64,
    pub clave_idempotencia: String,
    pub grupo_id: String,
    pub cuerpo: Value,
    pub estado: EstadoEnCola,
    pub motivo_rechazo: Option<String>,
    pub creado_en: String,
    pub actualizado_en: String,
}

pub struct BaseSincronizacion {
    conexion: Mutex<Connection>,
}

type Resultado<T> = Result<T, rusqlite::Error>;

impl BaseSincronizacion {
    /// Abre una conexión al archivo de la base. Debe llamarse después de
    /// `AlmacenEventosSqlite::abrir`, que es quien crea las tablas.
    pub fn abrir(ruta: &Path) -> Resultado<Self> {
        let conexion = Connection::open(ruta)?;
        conexion.busy_timeout(ESPERA_SI_OCUPADA)?;
        Ok(Self {
            conexion: Mutex::new(conexion),
        })
    }

    fn con<T>(&self, f: impl FnOnce(&Connection) -> Resultado<T>) -> Resultado<T> {
        // Un pánico con la conexión tomada no deja datos a medias (SQLite
        // revierte), así que se puede seguir usando.
        let conexion = self.conexion.lock().unwrap_or_else(|e| e.into_inner());
        f(&conexion)
    }

    // --- Cola de gastos ---------------------------------------------------

    /// Guarda el gasto con su clave. La clave se genera una sola vez, antes
    /// de este llamado, y no cambia en ningún reintento. Encolar dos veces la
    /// misma clave no duplica nada.
    pub fn encolar(
        &self,
        clave: &str,
        grupo_id: &str,
        cuerpo: &Value,
        ahora: &str,
    ) -> Resultado<()> {
        let datos = json!({ "grupo_id": grupo_id, "cuerpo": cuerpo }).to_string();
        self.con(|c| {
            c.execute(
                "INSERT OR IGNORE INTO cola_gastos
                    (clave_idempotencia, datos, estado, creado_en, actualizado_en)
                 VALUES (?1, ?2, 'pendiente', ?3, ?3)",
                params![clave, datos, ahora],
            )
            .map(|_| ())
        })
    }

    /// Los que faltan por enviar, en el orden en que se encolaron.
    pub fn por_enviar(&self) -> Resultado<Vec<GastoEnCola>> {
        self.consultar("WHERE estado = 'pendiente'")
    }

    /// Lo que la interfaz muestra: lo pendiente de envío y lo rechazado (con
    /// su motivo). Lo ya enviado ya es un gasto del grupo y no se lista.
    pub fn listar_cola(&self) -> Resultado<Vec<GastoEnCola>> {
        self.consultar("WHERE estado IN ('pendiente', 'rechazado')")
    }

    #[cfg(test)]
    pub fn buscar(&self, clave: &str) -> Resultado<Option<GastoEnCola>> {
        self.con(|c| {
            c.query_row(
                "SELECT orden, clave_idempotencia, datos, estado, motivo_rechazo, creado_en, actualizado_en
                 FROM cola_gastos WHERE clave_idempotencia = ?1",
                params![clave],
                fila_a_gasto,
            )
            .map(Some)
            .or_else(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                otro => Err(otro),
            })
        })
    }

    pub fn contar_por_enviar(&self) -> Resultado<i64> {
        self.con(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM cola_gastos WHERE estado = 'pendiente'",
                [],
                |f| f.get(0),
            )
        })
    }

    /// El servidor lo aceptó (201, o 200 si la clave ya estaba procesada).
    pub fn marcar_enviado(&self, clave: &str, ahora: &str) -> Resultado<()> {
        self.cambiar_estado(clave, "enviado", None, ahora)
    }

    /// El servidor lo rechazó: sale de la cola con su motivo y no bloquea a
    /// los que vienen detrás.
    pub fn marcar_rechazado(&self, clave: &str, motivo: &str, ahora: &str) -> Resultado<()> {
        self.cambiar_estado(clave, "rechazado", Some(motivo), ahora)
    }

    /// Solo se cambia lo que sigue pendiente: un gasto enviado nunca vuelve
    /// atrás.
    fn cambiar_estado(
        &self,
        clave: &str,
        estado: &str,
        motivo: Option<&str>,
        ahora: &str,
    ) -> Resultado<()> {
        self.con(|c| {
            c.execute(
                "UPDATE cola_gastos
                 SET estado = ?2, motivo_rechazo = ?3, actualizado_en = ?4
                 WHERE clave_idempotencia = ?1 AND estado = 'pendiente'",
                params![clave, estado, motivo, ahora],
            )
            .map(|_| ())
        })
    }

    fn consultar(&self, filtro: &str) -> Resultado<Vec<GastoEnCola>> {
        let sql = format!(
            "SELECT orden, clave_idempotencia, datos, estado, motivo_rechazo, creado_en, actualizado_en
             FROM cola_gastos {filtro} ORDER BY orden ASC"
        );
        self.con(|c| {
            let mut consulta = c.prepare(&sql)?;
            let filas = consulta.query_map([], fila_a_gasto)?;
            filas.collect()
        })
    }

    // --- Estado de sincronización ----------------------------------------

    /// Fecha de la última sincronización exitosa (RFC 3339), si hubo alguna.
    pub fn ultima_sincronizacion(&self) -> Resultado<Option<String>> {
        self.con(|c| {
            c.query_row(
                "SELECT ultima_sincronizacion FROM estado_sincronizacion WHERE id = 1",
                [],
                |f| f.get(0),
            )
        })
    }

    /// Solo para la demo: vuelve el cursor a 0 para pedir todo de nuevo y
    /// mostrar que el `origen_id` evita duplicar. No borra nada del libro.
    pub fn reiniciar_cursor(&self) -> Resultado<()> {
        self.con(|c| {
            c.execute(
                "UPDATE estado_sincronizacion SET cursor = 0 WHERE id = 1",
                [],
            )
            .map(|_| ())
        })
    }
}

fn fila_a_gasto(fila: &rusqlite::Row<'_>) -> rusqlite::Result<GastoEnCola> {
    let datos: String = fila.get(2)?;
    let datos: Value = serde_json::from_str(&datos).unwrap_or(Value::Null);
    let estado: String = fila.get(3)?;
    Ok(GastoEnCola {
        orden: fila.get(0)?,
        clave_idempotencia: fila.get(1)?,
        grupo_id: datos
            .get("grupo_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        cuerpo: datos.get("cuerpo").cloned().unwrap_or(Value::Null),
        estado: EstadoEnCola::desde_texto(&estado),
        motivo_rechazo: fila.get(4)?,
        creado_en: fila.get(5)?,
        actualizado_en: fila.get(6)?,
    })
}

#[cfg(test)]
pub(crate) mod pruebas {
    use std::path::{Path, PathBuf};

    use infraestructura::sqlite_eventos::AlmacenEventosSqlite;

    use super::BaseSincronizacion;

    /// Ruta de un archivo temporal único que se borra al soltarlo. Debe ir
    /// en el último campo de quien lo use: en Windows un archivo con
    /// conexiones abiertas no se puede borrar, y los campos se sueltan en
    /// el orden en que se declaran.
    pub struct ArchivoTemporal(PathBuf);

    impl ArchivoTemporal {
        pub fn nuevo() -> Self {
            let id = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let hilo = format!("{:?}", std::thread::current().id())
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>();
            Self(std::env::temp_dir().join(format!("sincronizacion_{id}_{hilo}.db")))
        }

        pub fn ruta(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for ArchivoTemporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// Archivo temporal con el esquema real (v3) y las dos conexiones que
    /// usa la app: el almacén del libro y la de sincronización.
    pub struct BaseDePrueba {
        pub libro: AlmacenEventosSqlite,
        pub base: BaseSincronizacion,
        _archivo: ArchivoTemporal,
    }

    impl BaseDePrueba {
        pub fn nueva() -> Self {
            let archivo = ArchivoTemporal::nuevo();
            let libro = AlmacenEventosSqlite::abrir(archivo.ruta()).unwrap();
            let base = BaseSincronizacion::abrir(archivo.ruta()).unwrap();
            Self {
                libro,
                base,
                _archivo: archivo,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::pruebas::BaseDePrueba;
    use super::*;
    use aplicacion::puertos::{AlmacenEventos, LoteDeCambios};

    const AHORA: &str = "2026-11-21T10:00:00Z";

    fn cuerpo(concepto: &str) -> Value {
        json!({ "concepto": concepto, "monto": "30.00", "fecha": "2026-11-21",
                "pagador": "ana", "regla": { "tipo": "iguales", "participantes": [] } })
    }

    #[test]
    fn encola_en_orden_y_guarda_la_clave_tal_cual() {
        let prueba = BaseDePrueba::nueva();
        prueba
            .base
            .encolar("k-1", "g-1", &cuerpo("Cena"), AHORA)
            .unwrap();
        prueba
            .base
            .encolar("k-2", "g-2", &cuerpo("Taxi"), AHORA)
            .unwrap();

        let cola = prueba.base.por_enviar().unwrap();

        assert_eq!(cola.len(), 2);
        assert_eq!(cola[0].clave_idempotencia, "k-1");
        assert_eq!(cola[0].grupo_id, "g-1");
        assert_eq!(cola[0].cuerpo["concepto"], "Cena");
        assert_eq!(cola[1].clave_idempotencia, "k-2");
        assert!(cola[0].orden < cola[1].orden);
    }

    #[test]
    fn encolar_la_misma_clave_dos_veces_no_duplica() {
        let prueba = BaseDePrueba::nueva();
        prueba
            .base
            .encolar("k-1", "g-1", &cuerpo("Cena"), AHORA)
            .unwrap();
        prueba
            .base
            .encolar("k-1", "g-1", &cuerpo("Otra"), AHORA)
            .unwrap();

        let cola = prueba.base.por_enviar().unwrap();

        assert_eq!(cola.len(), 1);
        assert_eq!(cola[0].cuerpo["concepto"], "Cena");
    }

    #[test]
    fn el_rechazado_guarda_su_motivo_y_el_enviado_sale_de_la_lista() {
        let prueba = BaseDePrueba::nueva();
        prueba
            .base
            .encolar("k-1", "g-1", &cuerpo("Cena"), AHORA)
            .unwrap();
        prueba
            .base
            .encolar("k-2", "g-1", &cuerpo("Taxi"), AHORA)
            .unwrap();

        prueba
            .base
            .marcar_rechazado("k-1", "Ya no eres miembro.", AHORA)
            .unwrap();
        prueba.base.marcar_enviado("k-2", AHORA).unwrap();

        assert!(prueba.base.por_enviar().unwrap().is_empty());
        let visibles = prueba.base.listar_cola().unwrap();
        assert_eq!(visibles.len(), 1);
        assert_eq!(visibles[0].estado, EstadoEnCola::Rechazado);
        assert_eq!(
            visibles[0].motivo_rechazo.as_deref(),
            Some("Ya no eres miembro.")
        );
    }

    #[test]
    fn un_enviado_no_vuelve_a_pendiente_ni_a_rechazado() {
        let prueba = BaseDePrueba::nueva();
        prueba
            .base
            .encolar("k-1", "g-1", &cuerpo("Cena"), AHORA)
            .unwrap();
        prueba.base.marcar_enviado("k-1", AHORA).unwrap();

        prueba.base.marcar_rechazado("k-1", "tarde", AHORA).unwrap();

        let gasto = prueba.base.buscar("k-1").unwrap().unwrap();
        assert_eq!(gasto.estado, EstadoEnCola::Enviado);
        assert_eq!(gasto.motivo_rechazo, None);
    }

    #[test]
    fn reiniciar_cursor_lo_deja_en_cero_sin_tocar_la_ultima_sincronizacion() {
        let mut prueba = BaseDePrueba::nueva();
        prueba
            .libro
            .aplicar_lote_de_cambios(LoteDeCambios {
                nuevo_cursor: 42,
                sincronizado_en: Some(AHORA.to_string()),
                ..LoteDeCambios::default()
            })
            .unwrap();
        assert_eq!(prueba.libro.cursor_sincronizacion().unwrap(), 42);

        prueba.base.reiniciar_cursor().unwrap();

        assert_eq!(prueba.libro.cursor_sincronizacion().unwrap(), 0);
        assert_eq!(
            prueba.base.ultima_sincronizacion().unwrap().as_deref(),
            Some(AHORA)
        );
    }
}
