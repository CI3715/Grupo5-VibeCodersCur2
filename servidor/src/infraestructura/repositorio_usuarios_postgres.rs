use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use sqlx::error::DatabaseError;

use crate::aplicacion::puertos::{ErrorRepositorioUsuarios, RepositorioUsuarios};
use crate::dominio::Usuario;

/// Implementación real de [`RepositorioUsuarios`] sobre Postgres.
///
/// Usa `sqlx::query`/`query_as` (verificadas en tiempo de ejecución, no las
/// macros `query!`/`query_as!`) a propósito: así el workspace compila sin
/// necesitar Postgres disponible en el momento de compilar — ver
/// docs/adr/0002-base-de-datos-del-servidor.md.
pub struct RepositorioUsuariosPostgres {
    pool: PgPool,
}

impl RepositorioUsuariosPostgres {
    pub fn nuevo(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Conecta y corre las migraciones (`servidor/migrations`) sobre
    /// `database_url`. Falla si Postgres no está disponible o si una
    /// migración ya aplicada fue modificada.
    ///
    /// El tiempo de espera del pool es generoso (`ESPERA_POOL`): en
    /// producción, Neon puede estar dormido y la primera conexión tarda en
    /// despertarlo.
    pub async fn conectar(database_url: &str) -> Result<Self, sqlx::Error> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(crate::configuracion::ESPERA_POOL)
            .connect(database_url)
            .await?;

        sqlx::migrate!("./migrations").run(&pool).await?;

        Ok(Self::nuevo(pool))
    }
}

/// Fila cruda de la tabla `usuarios`. Se convierte a [`Usuario`] con
/// [`TryFrom`], que revalida con las mismas reglas que el registro (si una
/// fila ya guardada no pasara esa validación, sería un dato corrupto, no
/// algo que el caller pueda resolver distinto de "error interno").
#[derive(sqlx::FromRow)]
struct FilaUsuario {
    id: String,
    nombre_usuario: String,
    nombre_visible: String,
    correo: String,
    hash_contrasena: String,
    fecha_alta: DateTime<Utc>,
}

impl TryFrom<FilaUsuario> for Usuario {
    type Error = ErrorRepositorioUsuarios;

    fn try_from(fila: FilaUsuario) -> Result<Self, Self::Error> {
        Usuario::nuevo(
            fila.id,
            fila.nombre_usuario,
            fila.nombre_visible,
            fila.correo,
            fila.hash_contrasena,
            fila.fecha_alta.to_rfc3339(),
        )
        .map_err(|_| ErrorRepositorioUsuarios::Interno)
    }
}

/// Traduce una violación de restricción única de Postgres al campo que
/// chocó, para que `RegistrarUsuario` pueda responder 409 indicándolo.
/// Cualquier otro error de base de datos se trata como interno: no es un
/// dato que el usuario pueda corregir reintentando con otro campo.
fn traducir_error_guardar(error: Box<dyn DatabaseError>) -> ErrorRepositorioUsuarios {
    if !error.is_unique_violation() {
        return ErrorRepositorioUsuarios::Interno;
    }

    match error.constraint() {
        Some("usuarios_nombre_usuario_key") => ErrorRepositorioUsuarios::NombreUsuarioDuplicado,
        Some("usuarios_correo_lower_idx") => ErrorRepositorioUsuarios::CorreoDuplicado,
        _ => ErrorRepositorioUsuarios::Interno,
    }
}

#[async_trait]
impl RepositorioUsuarios for RepositorioUsuariosPostgres {
    async fn buscar_por_id(&self, id: &str) -> Result<Option<Usuario>, ErrorRepositorioUsuarios> {
        let fila: Option<FilaUsuario> = sqlx::query_as(
            "SELECT id, nombre_usuario, nombre_visible, correo, hash_contrasena, fecha_alta
             FROM usuarios
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        fila.map(Usuario::try_from).transpose()
    }

    async fn buscar_por_nombre_usuario(
        &self,
        nombre_usuario: &str,
    ) -> Result<Option<Usuario>, ErrorRepositorioUsuarios> {
        let fila: Option<FilaUsuario> = sqlx::query_as(
            "SELECT id, nombre_usuario, nombre_visible, correo, hash_contrasena, fecha_alta
             FROM usuarios
             WHERE nombre_usuario = $1",
        )
        .bind(nombre_usuario)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        fila.map(Usuario::try_from).transpose()
    }

    async fn buscar_por_correo(
        &self,
        correo: &str,
    ) -> Result<Option<Usuario>, ErrorRepositorioUsuarios> {
        // Comparación sin distinguir mayúsculas en la propia consulta
        // (usa el índice de la migración), sin confiar en que quien llama
        // ya haya normalizado `correo`.
        let fila: Option<FilaUsuario> = sqlx::query_as(
            "SELECT id, nombre_usuario, nombre_visible, correo, hash_contrasena, fecha_alta
             FROM usuarios
             WHERE lower(correo) = lower($1)",
        )
        .bind(correo)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        fila.map(Usuario::try_from).transpose()
    }

    async fn guardar(&self, usuario: &Usuario) -> Result<(), ErrorRepositorioUsuarios> {
        let fecha_alta: DateTime<Utc> = usuario
            .fecha_alta()
            .parse()
            .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        let resultado = sqlx::query(
            "INSERT INTO usuarios
                (id, nombre_usuario, nombre_visible, correo, hash_contrasena, fecha_alta)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(usuario.id())
        .bind(usuario.nombre_usuario())
        .bind(usuario.nombre_visible())
        .bind(usuario.correo())
        .bind(usuario.hash_contrasena())
        .bind(fecha_alta)
        .execute(&self.pool)
        .await;

        match resultado {
            Ok(_) => Ok(()),
            Err(sqlx::Error::Database(error)) => Err(traducir_error_guardar(error)),
            Err(_) => Err(ErrorRepositorioUsuarios::Interno),
        }
    }
}

/// Estas pruebas necesitan Postgres de verdad corriendo (ver
/// servidor/docker-compose.yml) y se saltan si DATABASE_URL no está
/// configurada, para no romper `cargo test --workspace` en una máquina sin
/// Docker levantado.
#[cfg(test)]
mod tests {
    use serial_test::serial;

    use super::*;

    async fn conectar_o_saltar() -> Option<RepositorioUsuariosPostgres> {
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

        let repositorio = RepositorioUsuariosPostgres::conectar(&url)
            .await
            .expect("no se pudo conectar ni migrar Postgres");

        // Cada prueba corre contra su propia tabla vacía: las filas de
        // pruebas anteriores no deben interferir. CASCADE porque, desde la
        // Entrega 6, amistades/grupos/miembros_grupo/gastos_grupo/
        // partes_gasto tienen claves foráneas hacia usuarios — sin CASCADE
        // el TRUNCATE fallaría si otra prueba dejó filas ahí. #[serial] en
        // cada prueba evita que dos pruebas se trunquen la tabla una a la
        // otra mientras corren en paralelo.
        sqlx::query("TRUNCATE TABLE usuarios CASCADE")
            .execute(&repositorio.pool)
            .await
            .expect("no se pudo limpiar la tabla usuarios antes de la prueba");

        Some(repositorio)
    }

    fn usuario_de_prueba(id: &str, nombre_usuario: &str, correo: &str) -> Usuario {
        Usuario::nuevo(
            id.to_string(),
            nombre_usuario.to_string(),
            "Nombre de prueba".to_string(),
            correo.to_string(),
            "hash-de-prueba".to_string(),
            "2026-11-07T12:00:00Z".to_string(),
        )
        .expect("el usuario de prueba debe ser válido")
    }

    #[tokio::test]
    #[serial]
    async fn guardar_y_buscar_por_id_devuelve_el_mismo_usuario() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        let usuario = usuario_de_prueba("u-1", "prueba_uno", "prueba1@ejemplo.com");

        repositorio
            .guardar(&usuario)
            .await
            .expect("no se pudo guardar");

        let encontrado = repositorio
            .buscar_por_id("u-1")
            .await
            .expect("no se pudo buscar")
            .expect("debería existir");

        assert_eq!(encontrado.id(), usuario.id());
        assert_eq!(encontrado.nombre_usuario(), usuario.nombre_usuario());
        assert_eq!(encontrado.nombre_visible(), usuario.nombre_visible());
        assert_eq!(encontrado.correo(), usuario.correo());
        assert_eq!(encontrado.hash_contrasena(), usuario.hash_contrasena());
        assert_eq!(
            chrono::DateTime::parse_from_rfc3339(encontrado.fecha_alta()).unwrap(),
            chrono::DateTime::parse_from_rfc3339(usuario.fecha_alta()).unwrap()
        );
    }

    #[tokio::test]
    #[serial]
    async fn buscar_por_correo_ignora_mayusculas() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        let usuario = usuario_de_prueba("u-2", "prueba_dos", "prueba2@ejemplo.com");
        repositorio
            .guardar(&usuario)
            .await
            .expect("no se pudo guardar");

        let encontrado = repositorio
            .buscar_por_correo("PRUEBA2@EJEMPLO.COM")
            .await
            .expect("no se pudo buscar");

        assert!(encontrado.is_some());
    }

    #[tokio::test]
    #[serial]
    async fn guardar_nombre_de_usuario_repetido_devuelve_el_error_correcto() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        let primero = usuario_de_prueba("u-3", "repetido", "correo3@ejemplo.com");
        let segundo = usuario_de_prueba("u-4", "repetido", "otro-correo@ejemplo.com");

        repositorio
            .guardar(&primero)
            .await
            .expect("no se pudo guardar el primero");

        let error = repositorio.guardar(&segundo).await.unwrap_err();

        assert_eq!(error, ErrorRepositorioUsuarios::NombreUsuarioDuplicado);
    }

    #[tokio::test]
    #[serial]
    async fn guardar_correo_repetido_en_otras_mayusculas_devuelve_el_error_correcto() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        let primero = usuario_de_prueba("u-5", "usuario_cinco", "mismo@ejemplo.com");
        let segundo = usuario_de_prueba("u-6", "usuario_seis", "MISMO@EJEMPLO.COM");

        repositorio
            .guardar(&primero)
            .await
            .expect("no se pudo guardar el primero");

        let error = repositorio.guardar(&segundo).await.unwrap_err();

        assert_eq!(error, ErrorRepositorioUsuarios::CorreoDuplicado);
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
