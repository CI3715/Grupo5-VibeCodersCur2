use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use sqlx::error::DatabaseError;

use crate::aplicacion::puertos::{
    Amistad, ErrorRepositorioAmistades, EstadoAmistad, RepositorioAmistades,
};

/// Implementación real de [`RepositorioAmistades`] sobre Postgres.
pub struct RepositorioAmistadesPostgres {
    pool: PgPool,
}

impl RepositorioAmistadesPostgres {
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
struct FilaAmistad {
    id: String,
    emisor_id: String,
    destinatario_id: String,
    estado: String,
    fecha_alta: DateTime<Utc>,
    fecha_actualizacion: DateTime<Utc>,
}

impl TryFrom<FilaAmistad> for Amistad {
    type Error = ErrorRepositorioAmistades;

    fn try_from(fila: FilaAmistad) -> Result<Self, Self::Error> {
        Ok(Amistad {
            id: fila.id,
            emisor_id: fila.emisor_id,
            destinatario_id: fila.destinatario_id,
            estado: estado_desde_texto(&fila.estado)?,
            fecha_alta: fila.fecha_alta.to_rfc3339(),
            fecha_actualizacion: fila.fecha_actualizacion.to_rfc3339(),
        })
    }
}

fn estado_desde_texto(valor: &str) -> Result<EstadoAmistad, ErrorRepositorioAmistades> {
    match valor {
        "pendiente" => Ok(EstadoAmistad::Pendiente),
        "aceptada" => Ok(EstadoAmistad::Aceptada),
        "rechazada" => Ok(EstadoAmistad::Rechazada),
        "eliminada" => Ok(EstadoAmistad::Eliminada),
        _ => Err(ErrorRepositorioAmistades::Interno),
    }
}

fn estado_a_texto(estado: EstadoAmistad) -> &'static str {
    match estado {
        EstadoAmistad::Pendiente => "pendiente",
        EstadoAmistad::Aceptada => "aceptada",
        EstadoAmistad::Rechazada => "rechazada",
        EstadoAmistad::Eliminada => "eliminada",
    }
}

/// Traduce una violación de restricción de Postgres: una invitación
/// pendiente repetida entre la misma pareja (en cualquier sentido) choca
/// con `amistades_pendiente_pareja_idx`.
fn traducir_error_crear(error: Box<dyn DatabaseError>) -> ErrorRepositorioAmistades {
    if error.is_unique_violation() && error.constraint() == Some("amistades_pendiente_pareja_idx") {
        return ErrorRepositorioAmistades::InvitacionPendienteDuplicada;
    }
    ErrorRepositorioAmistades::Interno
}

#[async_trait]
impl RepositorioAmistades for RepositorioAmistadesPostgres {
    async fn crear(&self, amistad: &Amistad) -> Result<(), ErrorRepositorioAmistades> {
        let fecha_alta: DateTime<Utc> = amistad
            .fecha_alta
            .parse()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;
        let fecha_actualizacion: DateTime<Utc> = amistad
            .fecha_actualizacion
            .parse()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;

        let resultado = sqlx::query(
            "INSERT INTO amistades
                (id, emisor_id, destinatario_id, estado, fecha_alta, fecha_actualizacion)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(&amistad.id)
        .bind(&amistad.emisor_id)
        .bind(&amistad.destinatario_id)
        .bind(estado_a_texto(amistad.estado))
        .bind(fecha_alta)
        .bind(fecha_actualizacion)
        .execute(&self.pool)
        .await;

        match resultado {
            Ok(_) => Ok(()),
            Err(sqlx::Error::Database(error)) => Err(traducir_error_crear(error)),
            Err(_) => Err(ErrorRepositorioAmistades::Interno),
        }
    }

    async fn actualizar_estado(
        &self,
        id: &str,
        estado_esperado: EstadoAmistad,
        estado: EstadoAmistad,
    ) -> Result<bool, ErrorRepositorioAmistades> {
        let resultado = sqlx::query(
            "UPDATE amistades
             SET estado = $1, fecha_actualizacion = now()
             WHERE id = $2 AND estado = $3",
        )
        .bind(estado_a_texto(estado))
        .bind(id)
        .bind(estado_a_texto(estado_esperado))
        .execute(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioAmistades::Interno)?;

        Ok(resultado.rows_affected() == 1)
    }

    async fn buscar_por_id(&self, id: &str) -> Result<Option<Amistad>, ErrorRepositorioAmistades> {
        let fila: Option<FilaAmistad> = sqlx::query_as(
            "SELECT id, emisor_id, destinatario_id, estado, fecha_alta, fecha_actualizacion
             FROM amistades
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioAmistades::Interno)?;

        fila.map(Amistad::try_from).transpose()
    }

    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Amistad>, ErrorRepositorioAmistades> {
        let filas: Vec<FilaAmistad> = sqlx::query_as(
            "SELECT id, emisor_id, destinatario_id, estado, fecha_alta, fecha_actualizacion
             FROM amistades
             WHERE emisor_id = $1 OR destinatario_id = $1",
        )
        .bind(usuario_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioAmistades::Interno)?;

        filas.into_iter().map(Amistad::try_from).collect()
    }

    async fn son_amigos(
        &self,
        usuario_a: &str,
        usuario_b: &str,
    ) -> Result<bool, ErrorRepositorioAmistades> {
        // `query` genérico (sin tipar la fila): solo nos importa si existe
        // alguna, no su contenido.
        let fila = sqlx::query(
            "SELECT 1
             FROM amistades
             WHERE estado = 'aceptada'
               AND ((emisor_id = $1 AND destinatario_id = $2)
                 OR (emisor_id = $2 AND destinatario_id = $1))",
        )
        .bind(usuario_a)
        .bind(usuario_b)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioAmistades::Interno)?;

        Ok(fila.is_some())
    }
}

/// Estas pruebas necesitan Postgres de verdad (ver servidor/docker-compose.yml)
/// y se saltan si DATABASE_URL no está configurada.
#[cfg(test)]
mod tests {
    use serial_test::serial;

    use super::*;

    async fn conectar_o_saltar() -> Option<RepositorioAmistadesPostgres> {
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

        let repositorio = RepositorioAmistadesPostgres::conectar(&url)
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

    fn amistad_de_prueba(id: &str, emisor_id: &str, destinatario_id: &str) -> Amistad {
        Amistad {
            id: id.to_string(),
            emisor_id: emisor_id.to_string(),
            destinatario_id: destinatario_id.to_string(),
            estado: EstadoAmistad::Pendiente,
            fecha_alta: "2026-11-11T12:00:00+00:00".to_string(),
            fecha_actualizacion: "2026-11-11T12:00:00+00:00".to_string(),
        }
    }

    #[tokio::test]
    #[serial]
    async fn crear_y_buscar_por_id_devuelve_la_misma_amistad() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;

        let amistad = amistad_de_prueba("a-1", "ana", "beto");
        repositorio.crear(&amistad).await.expect("no se pudo crear");

        let encontrada = repositorio
            .buscar_por_id("a-1")
            .await
            .expect("no se pudo buscar")
            .expect("debería existir");

        assert_eq!(encontrada, amistad);
    }

    #[tokio::test]
    #[serial]
    async fn dos_invitaciones_pendientes_en_cualquier_sentido_se_rechazan() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;

        repositorio
            .crear(&amistad_de_prueba("a-1", "ana", "beto"))
            .await
            .expect("la primera invitación debería guardarse");

        let error_mismo_sentido = repositorio
            .crear(&amistad_de_prueba("a-2", "ana", "beto"))
            .await
            .unwrap_err();
        assert_eq!(
            error_mismo_sentido,
            ErrorRepositorioAmistades::InvitacionPendienteDuplicada
        );

        let error_sentido_inverso = repositorio
            .crear(&amistad_de_prueba("a-3", "beto", "ana"))
            .await
            .unwrap_err();
        assert_eq!(
            error_sentido_inverso,
            ErrorRepositorioAmistades::InvitacionPendienteDuplicada
        );
    }

    #[tokio::test]
    #[serial]
    async fn aceptar_una_invitacion_permite_crear_otra_despues_de_eliminarla() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;

        repositorio
            .crear(&amistad_de_prueba("a-1", "ana", "beto"))
            .await
            .expect("no se pudo crear");
        let aceptada = repositorio
            .actualizar_estado("a-1", EstadoAmistad::Pendiente, EstadoAmistad::Aceptada)
            .await
            .expect("no se pudo aceptar");
        assert!(aceptada);
        assert!(
            !repositorio
                .actualizar_estado("a-1", EstadoAmistad::Pendiente, EstadoAmistad::Rechazada)
                .await
                .expect("no se pudo comprobar la transición repetida")
        );

        assert!(
            repositorio
                .son_amigos("ana", "beto")
                .await
                .expect("no se pudo consultar")
        );

        repositorio
            .actualizar_estado("a-1", EstadoAmistad::Aceptada, EstadoAmistad::Eliminada)
            .await
            .expect("no se pudo eliminar");

        assert!(
            !repositorio
                .son_amigos("ana", "beto")
                .await
                .expect("no se pudo consultar")
        );

        // Al quedar eliminada, una nueva invitación entre los dos no debería chocar.
        repositorio
            .crear(&amistad_de_prueba("a-2", "ana", "beto"))
            .await
            .expect("debería poder invitar de nuevo tras eliminar la anterior");
    }

    #[tokio::test]
    #[serial]
    async fn listar_por_usuario_incluye_las_que_envio_y_las_que_recibio() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_usuario(&repositorio.pool, "carla").await;

        repositorio
            .crear(&amistad_de_prueba("a-1", "ana", "beto"))
            .await
            .expect("no se pudo crear");
        repositorio
            .crear(&amistad_de_prueba("a-2", "carla", "ana"))
            .await
            .expect("no se pudo crear");

        let amistades = repositorio
            .listar_por_usuario("ana")
            .await
            .expect("no se pudo listar");

        assert_eq!(amistades.len(), 2);
    }

    #[tokio::test]
    #[serial]
    async fn una_invitacion_pendiente_no_cuenta_como_amigos() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;

        repositorio
            .crear(&amistad_de_prueba("a-1", "ana", "beto"))
            .await
            .expect("no se pudo crear");

        assert!(
            !repositorio
                .son_amigos("ana", "beto")
                .await
                .expect("no se pudo consultar")
        );
    }

    #[tokio::test]
    #[serial]
    async fn eliminar_una_amistad_no_borra_grupos_ni_gastos() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;

        repositorio
            .crear(&amistad_de_prueba("a-1", "ana", "beto"))
            .await
            .expect("no se pudo crear");
        repositorio
            .actualizar_estado("a-1", EstadoAmistad::Pendiente, EstadoAmistad::Aceptada)
            .await
            .expect("no se pudo aceptar");

        // Un grupo y un gasto que no tienen ninguna relación con la tabla
        // amistades (no hay FK de grupos/gastos hacia amistades): eliminar
        // la amistad no debería poder arrastrarlos.
        sqlx::query(
            "INSERT INTO grupos (id, nombre, moneda, creador_id) VALUES ('g-1', 'Grupo', 'VES', 'ana')",
        )
        .execute(&repositorio.pool)
        .await
        .expect("no se pudo insertar el grupo");
        sqlx::query(
            "INSERT INTO gastos_grupo (id, grupo_id, autor_id, concepto, monto, fecha, pagador_id, tipo_regla)
             VALUES ('e-1', 'g-1', 'ana', 'Cena', 10.00, now(), 'ana', 'iguales')",
        )
        .execute(&repositorio.pool)
        .await
        .expect("no se pudo insertar el gasto");

        repositorio
            .actualizar_estado("a-1", EstadoAmistad::Aceptada, EstadoAmistad::Eliminada)
            .await
            .expect("no se pudo eliminar la amistad");

        let grupo_sigue: (i64,) = sqlx::query_as("SELECT count(*) FROM grupos WHERE id = 'g-1'")
            .fetch_one(&repositorio.pool)
            .await
            .expect("no se pudo consultar grupos");
        let gasto_sigue: (i64,) =
            sqlx::query_as("SELECT count(*) FROM gastos_grupo WHERE id = 'e-1'")
                .fetch_one(&repositorio.pool)
                .await
                .expect("no se pudo consultar gastos_grupo");

        assert_eq!(grupo_sigue.0, 1);
        assert_eq!(gasto_sigue.0, 1);
    }

    #[tokio::test]
    #[serial]
    async fn el_esquema_no_tiene_tablas_del_libro_personal() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };

        // INV-16: el servidor nunca tiene tablas de cuentas, movimientos,
        // saldos ni tasas — eso es exclusivamente local (SQLite por
        // dispositivo). Si algún PR llega a agregar una, esta prueba debe
        // fallar y decir cuál.
        let tablas: Vec<(String,)> = sqlx::query_as(
            "SELECT table_name FROM information_schema.tables WHERE table_schema = 'public'",
        )
        .fetch_all(&repositorio.pool)
        .await
        .expect("no se pudo listar las tablas del esquema");

        let prohibidas: Vec<&str> = tablas
            .iter()
            .map(|(nombre,)| nombre.as_str())
            .filter(|nombre| {
                nombre.contains("cuenta")
                    || nombre.contains("movimiento")
                    || nombre.contains("saldo")
                    || nombre.contains("tasa")
            })
            .collect();

        assert!(
            prohibidas.is_empty(),
            "el servidor no debería tener estas tablas (INV-16): {prohibidas:?}"
        );
    }
}
