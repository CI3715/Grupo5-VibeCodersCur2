use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use division::TipoRegla;
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::aplicacion::puertos::{
    ErrorRegistrarGastoIdempotente, ErrorRepositorioGastos, GastoGrupo, ParteGasto,
    RepositorioGastos, ResultadoRegistrarGasto,
};

/// Implementación real de [`RepositorioGastos`] sobre Postgres.
pub struct RepositorioGastosPostgres {
    pool: PgPool,
}

impl RepositorioGastosPostgres {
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
struct FilaGasto {
    id: String,
    grupo_id: String,
    autor_id: String,
    concepto: String,
    monto: Decimal,
    fecha: DateTime<Utc>,
    pagador_id: String,
    tipo_regla: String,
    fecha_alta: DateTime<Utc>,
}

impl TryFrom<FilaGasto> for GastoGrupo {
    type Error = ErrorRepositorioGastos;

    fn try_from(fila: FilaGasto) -> Result<Self, Self::Error> {
        Ok(GastoGrupo {
            id: fila.id,
            grupo_id: fila.grupo_id,
            autor_id: fila.autor_id,
            concepto: fila.concepto,
            monto: fila.monto,
            // La fecha del gasto es un día ("2026-11-12"), como en el contrato.
            fecha: fila.fecha.date_naive().to_string(),
            pagador_id: fila.pagador_id,
            tipo_regla: tipo_regla_desde_texto(&fila.tipo_regla)?,
            fecha_alta: fila.fecha_alta.to_rfc3339(),
        })
    }
}

#[derive(sqlx::FromRow)]
struct FilaParteGasto {
    usuario_id: String,
    valor_indicado: Option<Decimal>,
    monto_final: Decimal,
    con_residuo: bool,
}

impl From<FilaParteGasto> for ParteGasto {
    fn from(fila: FilaParteGasto) -> Self {
        ParteGasto {
            usuario_id: fila.usuario_id,
            valor_indicado: fila.valor_indicado,
            monto_final: fila.monto_final,
            con_residuo: fila.con_residuo,
        }
    }
}

fn tipo_regla_desde_texto(valor: &str) -> Result<TipoRegla, ErrorRepositorioGastos> {
    match valor {
        "iguales" => Ok(TipoRegla::Iguales),
        "porcentajes" => Ok(TipoRegla::Porcentajes),
        "montos" => Ok(TipoRegla::Montos),
        _ => Err(ErrorRepositorioGastos::Interno),
    }
}

fn tipo_regla_a_texto(tipo: TipoRegla) -> &'static str {
    match tipo {
        TipoRegla::Iguales => "iguales",
        TipoRegla::Porcentajes => "porcentajes",
        TipoRegla::Montos => "montos",
    }
}

/// La fecha del gasto llega como día ("2026-11-12", la del contrato HTTP) y
/// se guarda a medianoche UTC en la columna TIMESTAMPTZ. También acepta un
/// momento RFC 3339 completo.
fn fecha_del_gasto(texto: &str) -> Result<DateTime<Utc>, ErrorRepositorioGastos> {
    if let Ok(dia) = NaiveDate::parse_from_str(texto.trim(), "%Y-%m-%d") {
        return dia
            .and_hms_opt(0, 0, 0)
            .map(|momento| momento.and_utc())
            .ok_or(ErrorRepositorioGastos::Interno);
    }
    texto.parse().map_err(|_| ErrorRepositorioGastos::Interno)
}

#[async_trait]
impl RepositorioGastos for RepositorioGastosPostgres {
    async fn registrar(
        &self,
        gasto: &GastoGrupo,
        partes: &[ParteGasto],
    ) -> Result<(), ErrorRepositorioGastos> {
        let fecha = fecha_del_gasto(&gasto.fecha)?;
        let fecha_alta: DateTime<Utc> = gasto
            .fecha_alta
            .parse()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        // Todo o nada: si falla una parte, el gasto tampoco debe quedar
        // guardado.
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        sqlx::query(
            "INSERT INTO gastos_grupo
                (id, grupo_id, autor_id, concepto, monto, fecha, pagador_id, tipo_regla, fecha_alta)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&gasto.id)
        .bind(&gasto.grupo_id)
        .bind(&gasto.autor_id)
        .bind(&gasto.concepto)
        .bind(gasto.monto)
        .bind(fecha)
        .bind(&gasto.pagador_id)
        .bind(tipo_regla_a_texto(gasto.tipo_regla))
        .bind(fecha_alta)
        .execute(&mut *tx)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        for parte in partes {
            sqlx::query(
                "INSERT INTO partes_gasto
                    (gasto_id, usuario_id, valor_indicado, monto_final, con_residuo)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(&gasto.id)
            .bind(&parte.usuario_id)
            .bind(parte.valor_indicado)
            .bind(parte.monto_final)
            .bind(parte.con_residuo)
            .execute(&mut *tx)
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;
        }

        tx.commit()
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        Ok(())
    }

    async fn buscar_por_id(
        &self,
        id: &str,
    ) -> Result<Option<(GastoGrupo, Vec<ParteGasto>)>, ErrorRepositorioGastos> {
        let fila: Option<FilaGasto> = sqlx::query_as(
            "SELECT id, grupo_id, autor_id, concepto, monto, fecha, pagador_id, tipo_regla, fecha_alta
             FROM gastos_grupo
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        let Some(fila) = fila else {
            return Ok(None);
        };

        let partes: Vec<FilaParteGasto> = sqlx::query_as(
            "SELECT usuario_id, valor_indicado, monto_final, con_residuo
             FROM partes_gasto
             WHERE gasto_id = $1
             ORDER BY usuario_id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        Ok(Some((
            GastoGrupo::try_from(fila)?,
            partes.into_iter().map(ParteGasto::from).collect(),
        )))
    }

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<GastoGrupo>, ErrorRepositorioGastos> {
        let filas: Vec<FilaGasto> = sqlx::query_as(
            "SELECT id, grupo_id, autor_id, concepto, monto, fecha, pagador_id, tipo_regla, fecha_alta
             FROM gastos_grupo
             WHERE grupo_id = $1",
        )
        .bind(grupo_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        filas.into_iter().map(GastoGrupo::try_from).collect()
    }

    async fn registrar_idempotente(
        &self,
        usuario_id: &str,
        clave_idempotencia: &str,
        huella: &str,
        gasto: &GastoGrupo,
        partes: &[ParteGasto],
    ) -> Result<ResultadoRegistrarGasto, ErrorRegistrarGastoIdempotente> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        let existente: Option<(String, String)> = sqlx::query_as(
            "SELECT huella, gasto_id FROM claves_idempotencia
             WHERE usuario_id = $1 AND clave = $2",
        )
        .bind(usuario_id)
        .bind(clave_idempotencia)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        if let Some((huella_guardada, gasto_id)) = existente {
            if huella_guardada != huella {
                return Err(ErrorRegistrarGastoIdempotente::ClaveConDatosDistintos);
            }

            // No hace falta nada más de `tx`: no se escribió nada.
            let (gasto_existente, partes_existentes) = self
                .buscar_por_id(&gasto_id)
                .await?
                .ok_or(ErrorRepositorioGastos::Interno)?;

            return Ok(ResultadoRegistrarGasto::YaProcesado(
                Box::new(gasto_existente),
                partes_existentes,
            ));
        }

        let fecha = fecha_del_gasto(&gasto.fecha)?;
        let fecha_alta: DateTime<Utc> = gasto
            .fecha_alta
            .parse()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        // Obtenemos el nombre y la moneda del grupo dentro de la misma transacción
        // para que el gasto y sus eventos se creen de forma consistente.
        let (grupo_nombre, grupo_moneda): (String, String) = sqlx::query_as(
            "SELECT nombre, moneda
            FROM grupos
            WHERE id = $1",
        )
        .bind(&gasto.grupo_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        // El gasto va primero: `claves_idempotencia.gasto_id` apunta a
        // `gastos_grupo`. Si la clave choca con otra solicitud, el rollback
        // deshace también este INSERT.
        sqlx::query(
            "INSERT INTO gastos_grupo
                (id, grupo_id, autor_id, concepto, monto, fecha, pagador_id, tipo_regla, fecha_alta)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(&gasto.id)
        .bind(&gasto.grupo_id)
        .bind(&gasto.autor_id)
        .bind(&gasto.concepto)
        .bind(gasto.monto)
        .bind(fecha)
        .bind(&gasto.pagador_id)
        .bind(tipo_regla_a_texto(gasto.tipo_regla))
        .bind(fecha_alta)
        .execute(&mut *tx)
        .await
        .map_err(|_| ErrorRepositorioGastos::Interno)?;

        let resultado_clave = sqlx::query(
            "INSERT INTO claves_idempotencia (usuario_id, clave, huella, gasto_id)
            VALUES ($1, $2, $3, $4)",
        )
        .bind(usuario_id)
        .bind(clave_idempotencia)
        .bind(huella)
        .bind(&gasto.id)
        .execute(&mut *tx)
        .await;

        if let Err(error) = resultado_clave {
            // Dos solicitudes con la misma Idempotency-Key pueden llegar
            // simultáneamente. La restricción UNIQUE garantiza que solo una
            // transacción gane.
            let es_conflicto_unico = error
                .as_database_error()
                .is_some_and(|error_bd| error_bd.is_unique_violation());

            if !es_conflicto_unico {
                return Err(ErrorRepositorioGastos::Interno.into());
            }

            // Esta transacción ya está abortada por Postgres.
            // La revertimos antes de consultar el resultado ganador.
            tx.rollback()
                .await
                .map_err(|_| ErrorRepositorioGastos::Interno)?;

            let existente: Option<(String, String)> = sqlx::query_as(
                "SELECT huella, gasto_id
                    FROM claves_idempotencia
                    WHERE usuario_id = $1
                    AND clave = $2",
            )
            .bind(usuario_id)
            .bind(clave_idempotencia)
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

            let Some((huella_guardada, gasto_id)) = existente else {
                return Err(ErrorRepositorioGastos::Interno.into());
            };

            if huella_guardada != huella {
                return Err(ErrorRegistrarGastoIdempotente::ClaveConDatosDistintos);
            }

            let (gasto_existente, partes_existentes) = self
                .buscar_por_id(&gasto_id)
                .await?
                .ok_or(ErrorRepositorioGastos::Interno)?;

            return Ok(ResultadoRegistrarGasto::YaProcesado(
                Box::new(gasto_existente),
                partes_existentes,
            ));
        }

        for parte in partes {
            sqlx::query(
                "INSERT INTO partes_gasto
                    (gasto_id, usuario_id, valor_indicado, monto_final, con_residuo)
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(&gasto.id)
            .bind(&parte.usuario_id)
            .bind(parte.valor_indicado)
            .bind(parte.monto_final)
            .bind(parte.con_residuo)
            .execute(&mut *tx)
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

            // Un evento por participante — a nadie más. Un miembro excluido
            // de esta división simplemente no aparece en `partes`.
            //
            // Este es el evento remoto que descargará la aplicación.
            let datos_evento = serde_json::json!({
                "grupo_id": gasto.grupo_id,
                "grupo_nombre": grupo_nombre,
                "gasto_id": gasto.id,
                "concepto": gasto.concepto,
                "fecha": gasto.fecha,
                "moneda": grupo_moneda,
                "monto": parte.monto_final.to_string(),
                "con_residuo": parte.con_residuo,
            });

            sqlx::query(
                "INSERT INTO registro_cambios (id, usuario_id, tipo, datos, gasto_id)
                 VALUES ($1, $2, 'ParteDeGastoDeGrupo', $3, $4)",
            )
            .bind(Uuid::new_v4().to_string())
            .bind(&parte.usuario_id)
            .bind(datos_evento)
            .bind(&gasto.id)
            .execute(&mut *tx)
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;
        }

        tx.commit()
            .await
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        Ok(ResultadoRegistrarGasto::Creado)
    }
}

/// Estas pruebas necesitan Postgres de verdad (ver servidor/docker-compose.yml)
/// y se saltan si DATABASE_URL no está configurada.
#[cfg(test)]
mod tests_fecha {
    use super::*;

    #[test]
    fn la_fecha_del_gasto_acepta_el_dia_del_contrato() {
        assert_eq!(
            fecha_del_gasto("2026-11-12").unwrap().to_rfc3339(),
            "2026-11-12T00:00:00+00:00"
        );
        assert_eq!(
            fecha_del_gasto("2026-11-12T15:30:00Z")
                .unwrap()
                .date_naive()
                .to_string(),
            "2026-11-12"
        );
        assert!(fecha_del_gasto("12/11/2026").is_err());
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;
    use serial_test::serial;

    use super::*;

    async fn conectar_o_saltar() -> Option<RepositorioGastosPostgres> {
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

        let repositorio = RepositorioGastosPostgres::conectar(&url)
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

    fn gasto_de_prueba(id: &str, grupo_id: &str, pagador_id: &str) -> GastoGrupo {
        GastoGrupo {
            id: id.to_string(),
            grupo_id: grupo_id.to_string(),
            autor_id: pagador_id.to_string(),
            concepto: "Cena".to_string(),
            monto: dec!(100.00),
            fecha: "2026-11-11".to_string(),
            pagador_id: pagador_id.to_string(),
            tipo_regla: TipoRegla::Iguales,
            fecha_alta: "2026-11-11T12:00:00+00:00".to_string(),
        }
    }

    fn partes_de_prueba() -> Vec<ParteGasto> {
        vec![
            ParteGasto {
                usuario_id: "ana".to_string(),
                valor_indicado: None,
                monto_final: dec!(33.34),
                con_residuo: true,
            },
            ParteGasto {
                usuario_id: "beto".to_string(),
                valor_indicado: None,
                monto_final: dec!(33.33),
                con_residuo: false,
            },
            ParteGasto {
                usuario_id: "carla".to_string(),
                valor_indicado: None,
                monto_final: dec!(33.33),
                con_residuo: false,
            },
        ]
    }

    #[tokio::test]
    #[serial]
    async fn registrar_y_buscar_por_id_conserva_el_monto_y_las_partes_sin_perder_decimales() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_usuario(&repositorio.pool, "carla").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana");
        let partes = partes_de_prueba();

        repositorio
            .registrar(&gasto, &partes)
            .await
            .expect("no se pudo registrar");

        let (gasto_leido, partes_leidas) = repositorio
            .buscar_por_id("e-1")
            .await
            .expect("no se pudo buscar")
            .expect("debería existir");

        assert_eq!(gasto_leido, gasto);
        assert_eq!(partes_leidas, partes);

        let suma: Decimal = partes_leidas.iter().map(|parte| parte.monto_final).sum();
        assert_eq!(suma, gasto.monto);
    }

    #[tokio::test]
    #[serial]
    async fn si_falla_una_parte_no_queda_el_gasto_a_medias() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana");
        // "beto" no existe como usuario: la clave foránea de partes_gasto
        // debe rechazar esta parte y, con ella, todo el INSERT del gasto.
        let partes = vec![ParteGasto {
            usuario_id: "beto".to_string(),
            valor_indicado: None,
            monto_final: dec!(100.00),
            con_residuo: false,
        }];

        let resultado = repositorio.registrar(&gasto, &partes).await;
        assert!(resultado.is_err());

        let encontrado = repositorio
            .buscar_por_id("e-1")
            .await
            .expect("no se pudo buscar");
        assert_eq!(encontrado, None);
    }

    #[tokio::test]
    #[serial]
    async fn listar_por_grupo_devuelve_los_gastos_del_grupo() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        repositorio
            .registrar(&gasto_de_prueba("e-1", "g-1", "ana"), &[])
            .await
            .expect("no se pudo registrar");

        let gastos = repositorio
            .listar_por_grupo("g-1")
            .await
            .expect("no se pudo listar");

        assert_eq!(gastos.len(), 1);
        assert_eq!(gastos[0].id, "e-1");
    }

    #[tokio::test]
    #[serial]
    async fn registrar_idempotente_crea_el_gasto_y_un_evento_por_participante() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_usuario(&repositorio.pool, "beto").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana");
        let partes = partes_de_prueba_dos("ana", "beto");

        let resultado = repositorio
            .registrar_idempotente("ana", "clave-1", "huella-1", &gasto, &partes)
            .await
            .expect("no se pudo registrar");

        assert_eq!(resultado, ResultadoRegistrarGasto::Creado);

        let eventos_ana: (i64,) =
            sqlx::query_as("SELECT count(*) FROM registro_cambios WHERE usuario_id = 'ana'")
                .fetch_one(&repositorio.pool)
                .await
                .expect("no se pudo consultar");
        let eventos_beto: (i64,) =
            sqlx::query_as("SELECT count(*) FROM registro_cambios WHERE usuario_id = 'beto'")
                .fetch_one(&repositorio.pool)
                .await
                .expect("no se pudo consultar");

        assert_eq!(eventos_ana.0, 1);
        assert_eq!(eventos_beto.0, 1);
        // El evento remoto debe tener el tipo y el payload que consume
        // la sincronización de Entrega 7.
        let (tipo, datos): (String, serde_json::Value) = sqlx::query_as(
            "SELECT tipo, datos
            FROM registro_cambios
            WHERE usuario_id = 'ana'",
        )
        .fetch_one(&repositorio.pool)
        .await
        .expect("no se pudo consultar el evento");

        assert_eq!(tipo, "ParteDeGastoDeGrupo");

        assert_eq!(datos["grupo_id"], "g-1");

        assert_eq!(datos["grupo_nombre"], "Grupo de prueba");

        assert_eq!(datos["gasto_id"], "e-1");

        assert_eq!(datos["concepto"], "Cena");

        assert_eq!(datos["fecha"], "2026-11-11");

        assert_eq!(datos["moneda"], "VES");

        assert_eq!(datos["monto"], "50.00");

        assert_eq!(datos["con_residuo"], false);
    }

    #[tokio::test]
    #[serial]
    async fn la_misma_clave_con_la_misma_huella_devuelve_el_gasto_ya_creado() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana");
        let partes = partes_de_prueba_una("ana");

        repositorio
            .registrar_idempotente("ana", "clave-1", "huella-1", &gasto, &partes)
            .await
            .expect("no se pudo registrar la primera vez");

        let resultado = repositorio
            .registrar_idempotente("ana", "clave-1", "huella-1", &gasto, &partes)
            .await
            .expect("el reintento con la misma huella no debería fallar");

        match resultado {
            ResultadoRegistrarGasto::YaProcesado(gasto_existente, _) => {
                assert_eq!(gasto_existente.id, "e-1");
            }
            ResultadoRegistrarGasto::Creado => panic!("no debería crear un segundo gasto"),
        }

        let cantidad_gastos: (i64,) = sqlx::query_as("SELECT count(*) FROM gastos_grupo")
            .fetch_one(&repositorio.pool)
            .await
            .expect("no se pudo consultar");
        assert_eq!(cantidad_gastos.0, 1);
    }

    #[tokio::test]
    #[serial]
    async fn la_misma_clave_con_otra_huella_devuelve_el_conflicto() {
        let Some(repositorio) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&repositorio.pool, "ana").await;
        insertar_grupo(&repositorio.pool, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana");
        let partes = partes_de_prueba_una("ana");

        repositorio
            .registrar_idempotente("ana", "clave-1", "huella-1", &gasto, &partes)
            .await
            .expect("no se pudo registrar la primera vez");

        let otro_gasto = gasto_de_prueba("e-2", "g-1", "ana");
        let error = repositorio
            .registrar_idempotente("ana", "clave-1", "huella-2", &otro_gasto, &partes)
            .await
            .unwrap_err();

        assert_eq!(
            error,
            ErrorRegistrarGastoIdempotente::ClaveConDatosDistintos
        );
    }

    fn partes_de_prueba_una(usuario: &str) -> Vec<ParteGasto> {
        vec![ParteGasto {
            usuario_id: usuario.to_string(),
            valor_indicado: None,
            monto_final: dec!(100.00),
            con_residuo: false,
        }]
    }

    fn partes_de_prueba_dos(a: &str, b: &str) -> Vec<ParteGasto> {
        vec![
            ParteGasto {
                usuario_id: a.to_string(),
                valor_indicado: None,
                monto_final: dec!(50.00),
                con_residuo: false,
            },
            ParteGasto {
                usuario_id: b.to_string(),
                valor_indicado: None,
                monto_final: dec!(50.00),
                con_residuo: false,
            },
        ]
    }
}
