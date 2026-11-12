use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use sqlx::error::DatabaseError;

use crate::aplicacion::puertos::{
    ErrorRepositorioMiembros, EstadoMiembro, Miembro, RepositorioMiembros, RolMiembro,
};

/// Implementación real de [`RepositorioMiembros`] sobre Postgres.
///
/// PROVISIONAL (ver `aplicacion::puertos`): este repositorio implementa un
/// contrato que Daniela todavía tiene que confirmar o ajustar.
pub struct RepositorioMiembrosPostgres {
    pool: PgPool,
}

impl RepositorioMiembrosPostgres {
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
struct FilaMiembro {
    grupo_id: String,
    usuario_id: String,
    rol: String,
    estado_invitacion: String,
    fecha_alta: DateTime<Utc>,
    fecha_actualizacion: DateTime<Utc>,
}

impl TryFrom<FilaMiembro> for Miembro {
    type Error = ErrorRepositorioMiembros;

    fn try_from(fila: FilaMiembro) -> Result<Self, Self::Error> {
        Ok(Miembro {
            grupo_id: fila.grupo_id,
            usuario_id: fila.usuario_id,
            rol: rol_desde_texto(&fila.rol)?,
            estado: estado_desde_texto(&fila.estado_invitacion)?,
            fecha_alta: fila.fecha_alta.to_rfc3339(),
            fecha_actualizacion: fila.fecha_actualizacion.to_rfc3339(),
        })
    }
}

fn rol_desde_texto(valor: &str) -> Result<RolMiembro, ErrorRepositorioMiembros> {
    match valor {
        "administrador" => Ok(RolMiembro::Administrador),
        "miembro" => Ok(RolMiembro::Miembro),
        _ => Err(ErrorRepositorioMiembros::Interno),
    }
}

fn rol_a_texto(rol: RolMiembro) -> &'static str {
    match rol {
        RolMiembro::Administrador => "administrador",
        RolMiembro::Miembro => "miembro",
    }
}

fn estado_desde_texto(valor: &str) -> Result<EstadoMiembro, ErrorRepositorioMiembros> {
    match valor {
        "invitado" => Ok(EstadoMiembro::Invitado),
        "aceptado" => Ok(EstadoMiembro::Aceptado),
        "rechazado" => Ok(EstadoMiembro::Rechazado),
        _ => Err(ErrorRepositorioMiembros::Interno),
    }
}

/// Traduce una violación de restricción de Postgres: invitar a alguien que
/// ya es miembro (o ya fue invitado) choca con la clave primaria
/// (grupo_id, usuario_id).
fn traducir_error_invitar(error: Box<dyn DatabaseError>) -> ErrorRepositorioMiembros {
    if error.is_unique_violation() && error.constraint() == Some("miembros_grupo_pkey") {
        return ErrorRepositorioMiembros::YaEsMiembro;
    }
    ErrorRepositorioMiembros::Interno
}

#[async_trait]
impl RepositorioMiembros for RepositorioMiembrosPostgres {
    async fn invitar(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        rol: RolMiembro,
    ) -> Result<(), ErrorRepositorioMiembros> {
        let resultado = sqlx::query(
            "INSERT INTO miembros_grupo (grupo_id, usuario_id, rol, estado_invitacion)
             VALUES ($1, $2, $3, 'invitado')",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .bind(rol_a_texto(rol))
        .execute(&self.pool)
        .await;

        match resultado {
            Ok(_) => Ok(()),
            Err(sqlx::Error::Database(error)) => Err(traducir_error_invitar(error)),
            Err(_) => Err(ErrorRepositorioMiembros::Interno),
        }
    }

    async fn responder(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        aceptar: bool,
    ) -> Result<(), ErrorRepositorioMiembros> {
        let estado = if aceptar { "aceptado" } else { "rechazado" };

        sqlx::query(
            "UPDATE miembros_grupo
             SET estado_invitacion = $1, fecha_actualizacion = now()
             WHERE grupo_id = $2 AND usuario_id = $3",
        )
        .bind(estado)
        .bind(grupo_id)
        .bind(usuario_id)
        .execute(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(())
    }

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
        let filas: Vec<FilaMiembro> = sqlx::query_as(
            "SELECT grupo_id, usuario_id, rol, estado_invitacion, fecha_alta, fecha_actualizacion
             FROM miembros_grupo
             WHERE grupo_id = $1",
        )
        .bind(grupo_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        filas.into_iter().map(Miembro::try_from).collect()
    }

    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
        let filas: Vec<FilaMiembro> = sqlx::query_as(
            "SELECT grupo_id, usuario_id, rol, estado_invitacion, fecha_alta, fecha_actualizacion
             FROM miembros_grupo
             WHERE usuario_id = $1",
        )
        .bind(usuario_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        filas.into_iter().map(Miembro::try_from).collect()
    }

    async fn es_miembro_aceptado(
        &self,
        grupo_id: &str,
        usuario_id: &str,
    ) -> Result<bool, ErrorRepositorioMiembros> {
        // `query` genérico (sin tipar la fila): solo nos importa si existe
        // alguna, no su contenido.
        let fila = sqlx::query(
            "SELECT 1
             FROM miembros_grupo
             WHERE grupo_id = $1 AND usuario_id = $2 AND estado_invitacion = 'aceptado'",
        )
        .bind(grupo_id)
        .bind(usuario_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(fila.is_some())
    }
}

/// Estas pruebas necesitan Postgres de verdad (ver servidor/docker-compose.yml)
/// y se saltan si DATABASE_URL no está configurada.
#[cfg(test)]
mod tests {
    use serial_test::serial;

    use super::*;

    async fn conectar_o_saltar() -> Option<RepositorioMiembrosPostgres> {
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

        let repositorio = RepositorioMiembrosPostgres::conectar(&url)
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

    async fn insertar_grupo(pool: &PgPool, id: &str, creador_id: &str) {
        sqlx::query(
            "INSERT INTO grupos (id, nombre, moneda, creador_id)
             VALUES ($1, 'Grupo de prueba', 'VES', $2)",
        )
        .bind(id)
        .bind(creador_id)
        .execute(pool)
        .await
        .expect("no se pudo insertar el grupo de prueba");
    }

    #[tokio::test]
    #[serial]
    async fn invitar_y_listar_por_grupo_devuelve_el_invitado() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        repositorio
            .invitar("g-1", "beto", RolMiembro::Miembro)
            .await
            .expect("no se pudo invitar");

        let miembros = repositorio
            .listar_por_grupo("g-1")
            .await
            .expect("no se pudo listar");

        assert_eq!(miembros.len(), 1);
        assert_eq!(miembros[0].usuario_id, "beto");
        assert_eq!(miembros[0].estado, EstadoMiembro::Invitado);
    }

    #[tokio::test]
    #[serial]
    async fn invitar_dos_veces_a_la_misma_persona_devuelve_el_error_correcto() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        repositorio
            .invitar("g-1", "beto", RolMiembro::Miembro)
            .await
            .expect("no se pudo invitar la primera vez");

        let error = repositorio
            .invitar("g-1", "beto", RolMiembro::Miembro)
            .await
            .unwrap_err();

        assert_eq!(error, ErrorRepositorioMiembros::YaEsMiembro);
    }

    #[tokio::test]
    #[serial]
    async fn un_invitado_no_aceptado_no_cuenta_como_miembro() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        repositorio
            .invitar("g-1", "beto", RolMiembro::Miembro)
            .await
            .expect("no se pudo invitar");

        assert!(
            !repositorio
                .es_miembro_aceptado("g-1", "beto")
                .await
                .expect("no se pudo consultar")
        );

        repositorio
            .responder("g-1", "beto", true)
            .await
            .expect("no se pudo responder");

        assert!(
            repositorio
                .es_miembro_aceptado("g-1", "beto")
                .await
                .expect("no se pudo consultar")
        );
    }

    #[tokio::test]
    #[serial]
    async fn rechazar_una_invitacion_no_cuenta_como_miembro_aceptado() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        repositorio
            .invitar("g-1", "beto", RolMiembro::Miembro)
            .await
            .expect("no se pudo invitar");
        repositorio
            .responder("g-1", "beto", false)
            .await
            .expect("no se pudo responder");

        assert!(
            !repositorio
                .es_miembro_aceptado("g-1", "beto")
                .await
                .expect("no se pudo consultar")
        );
    }
}
