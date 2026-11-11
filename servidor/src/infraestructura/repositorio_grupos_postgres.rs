use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::aplicacion::puertos::{ErrorRepositorioGrupos, Grupo, RepositorioGrupos};

/// Implementación real de [`RepositorioGrupos`] sobre Postgres.
///
/// PROVISIONAL (ver `aplicacion::puertos`): este repositorio implementa un
/// contrato que Daniela todavía tiene que confirmar o ajustar.
pub struct RepositorioGruposPostgres {
    pool: PgPool,
}

impl RepositorioGruposPostgres {
    pub fn nuevo(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn conectar(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = PgPool::connect(database_url).await?;

        sqlx::migrate!("./migrations").run(&pool).await?;

        Ok(Self::nuevo(pool))
    }
}

#[derive(sqlx::FromRow)]
struct FilaGrupo {
    id: String,
    nombre: String,
    descripcion: Option<String>,
    moneda: String,
    fecha_actividad: Option<String>,
    creador_id: String,
    fecha_alta: DateTime<Utc>,
}

impl From<FilaGrupo> for Grupo {
    fn from(fila: FilaGrupo) -> Self {
        Grupo {
            id: fila.id,
            nombre: fila.nombre,
            descripcion: fila.descripcion,
            moneda: fila.moneda,
            fecha_actividad: fila.fecha_actividad,
            creador_id: fila.creador_id,
            fecha_alta: fila.fecha_alta.to_rfc3339(),
        }
    }
}

#[async_trait]
impl RepositorioGrupos for RepositorioGruposPostgres {
    async fn crear(&self, grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos> {
        let fecha_alta: DateTime<Utc> = grupo
            .fecha_alta
            .parse()
            .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        sqlx::query(
            "INSERT INTO grupos
                (id, nombre, descripcion, moneda, fecha_actividad, creador_id, fecha_alta)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(&grupo.id)
        .bind(&grupo.nombre)
        .bind(&grupo.descripcion)
        .bind(&grupo.moneda)
        .bind(&grupo.fecha_actividad)
        .bind(&grupo.creador_id)
        .bind(fecha_alta)
        .execute(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        Ok(())
    }

    async fn buscar_por_id(&self, id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos> {
        let fila: Option<FilaGrupo> = sqlx::query_as(
            "SELECT id, nombre, descripcion, moneda, fecha_actividad, creador_id, fecha_alta
             FROM grupos
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        Ok(fila.map(Grupo::from))
    }

    async fn listar_por_miembro(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Grupo>, ErrorRepositorioGrupos> {
        let filas: Vec<FilaGrupo> = sqlx::query_as(
            "SELECT g.id, g.nombre, g.descripcion, g.moneda, g.fecha_actividad, g.creador_id, g.fecha_alta
             FROM grupos g
             JOIN miembros_grupo m ON m.grupo_id = g.id
             WHERE m.usuario_id = $1 AND m.estado_invitacion = 'aceptado'",
        )
        .bind(usuario_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        Ok(filas.into_iter().map(Grupo::from).collect())
    }
}

/// Estas pruebas necesitan Postgres de verdad (ver servidor/docker-compose.yml)
/// y se saltan si DATABASE_URL no está configurada.
#[cfg(test)]
mod tests {
    use serial_test::serial;

    use super::*;

    async fn conectar_o_saltar() -> Option<RepositorioGruposPostgres> {
        let url = match std::env::var("DATABASE_URL") {
            Ok(url) => url,
            Err(_) => {
                eprintln!(
                    "DATABASE_URL no está configurada: se salta esta prueba. \
                     Levanta Postgres con `docker compose up -d` en servidor/ \
                     y exporta DATABASE_URL (ver README)."
                );
                return None;
            }
        };

        let repositorio = RepositorioGruposPostgres::conectar(&url)
            .await
            .expect("no se pudo conectar ni migrar Postgres");

        sqlx::query("TRUNCATE TABLE usuarios CASCADE")
            .execute(&repositorio.pool)
            .await
            .expect("no se pudo limpiar las tablas antes de la prueba");

        Some(repositorio)
    }

    async fn insertar_usuario(pool: &PgPool, id: &str) {
        sqlx::query(
            "INSERT INTO usuarios
                (id, nombre_usuario, nombre_visible, correo, hash_contrasena, fecha_alta)
             VALUES ($1, $1, $1, $1 || '@ejemplo.com', 'hash-de-prueba', now())",
        )
        .bind(id)
        .execute(pool)
        .await
        .expect("no se pudo insertar el usuario de prueba");
    }

    async fn insertar_miembro(pool: &PgPool, grupo_id: &str, usuario_id: &str, estado: &str) {
        sqlx::query(
            "INSERT INTO miembros_grupo (grupo_id, usuario_id, rol, estado_invitacion)
             VALUES ($1, $2, 'miembro', $3)",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .bind(estado)
        .execute(pool)
        .await
        .expect("no se pudo insertar el miembro de prueba");
    }

    fn grupo_de_prueba(id: &str, creador_id: &str) -> Grupo {
        Grupo {
            id: id.to_string(),
            nombre: "Viaje a Mérida".to_string(),
            descripcion: Some("Gastos del fin de semana".to_string()),
            moneda: "VES".to_string(),
            fecha_actividad: Some("marzo 2026".to_string()),
            creador_id: creador_id.to_string(),
            fecha_alta: "2026-11-11T12:00:00+00:00".to_string(),
        }
    }

    #[tokio::test]
    #[serial]
    async fn crear_y_buscar_por_id_devuelve_el_mismo_grupo() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;

        let grupo = grupo_de_prueba("g-1", "ana");
        repositorio.crear(&grupo).await.expect("no se pudo crear");

        let encontrado = repositorio
            .buscar_por_id("g-1")
            .await
            .expect("no se pudo buscar")
            .expect("debería existir");

        assert_eq!(encontrado, grupo);
    }

    #[tokio::test]
    #[serial]
    async fn listar_por_miembro_solo_incluye_grupos_con_invitacion_aceptada() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;

        repositorio
            .crear(&grupo_de_prueba("g-1", "ana"))
            .await
            .expect("no se pudo crear g-1");
        repositorio
            .crear(&grupo_de_prueba("g-2", "ana"))
            .await
            .expect("no se pudo crear g-2");

        insertar_miembro(&repositorio.pool, "g-1", "beto", "aceptado").await;
        insertar_miembro(&repositorio.pool, "g-2", "beto", "invitado").await;

        let grupos = repositorio
            .listar_por_miembro("beto")
            .await
            .expect("no se pudo listar");

        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].id, "g-1");
    }

    #[tokio::test]
    #[serial]
    async fn buscar_por_id_que_no_existe_devuelve_none() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };

        let resultado = repositorio
            .buscar_por_id("no-existe")
            .await
            .expect("no se pudo buscar");

        assert_eq!(resultado, None);
    }
}
