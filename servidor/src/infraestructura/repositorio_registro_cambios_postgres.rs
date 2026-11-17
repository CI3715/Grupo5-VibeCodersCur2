use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::PgPool;

use crate::aplicacion::puertos::{
    Cambio, ErrorRepositorioRegistroCambios, LoteCambios, RepositorioRegistroCambios,
};

/// Implementación real de [`RepositorioRegistroCambios`] sobre Postgres.
///
/// Solo lee: quien escribe en `registro_cambios` es
/// [`crate::infraestructura::RepositorioGastosPostgres::registrar_idempotente`],
/// dentro de la misma transacción que crea el gasto.
///
/// PROVISIONAL (ver `aplicacion::puertos`): Daniela debe confirmar o
/// ajustar esta firma.
pub struct RepositorioRegistroCambiosPostgres {
    pool: PgPool,
}

impl RepositorioRegistroCambiosPostgres {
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
struct FilaCambio {
    id: String,
    posicion: i64,
    tipo: String,
    datos: serde_json::Value,
    creado_en: DateTime<Utc>,
}

#[async_trait]
impl RepositorioRegistroCambios for RepositorioRegistroCambiosPostgres {
    async fn leer_cambios(
        &self,
        usuario_id: &str,
        desde: i64,
        limite: u32,
    ) -> Result<LoteCambios, ErrorRepositorioRegistroCambios> {
        // Pedimos una fila de más para saber si hay_mas sin una segunda
        // consulta (COUNT aparte).
        let limite_consulta = i64::from(limite) + 1;

        let mut filas: Vec<FilaCambio> = sqlx::query_as(
            "SELECT id, posicion, tipo, datos, creado_en
             FROM registro_cambios
             WHERE usuario_id = $1 AND posicion > $2
             ORDER BY posicion ASC
             LIMIT $3",
        )
        .bind(usuario_id)
        .bind(desde)
        .bind(limite_consulta)
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ErrorRepositorioRegistroCambios::Interno)?;

        let hay_mas = filas.len() as u64 > u64::from(limite);
        filas.truncate(limite as usize);

        let cursor = filas.last().map_or(desde, |fila| fila.posicion);

        let cambios = filas
            .into_iter()
            .map(|fila| Cambio {
                id: fila.id,
                posicion: fila.posicion,
                tipo: fila.tipo,
                datos: fila.datos.to_string(),
                creado_en: fila.creado_en.to_rfc3339(),
            })
            .collect();

        Ok(LoteCambios {
            cambios,
            cursor,
            hay_mas,
        })
    }
}

/// Estas pruebas necesitan Postgres de verdad (ver servidor/docker-compose.yml)
/// y se saltan si DATABASE_URL no está configurada.
#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;
    use serial_test::serial;

    use super::*;
    use crate::aplicacion::puertos::{GastoGrupo, ParteGasto, RepositorioGastos};
    use crate::infraestructura::RepositorioGastosPostgres;
    use division::TipoRegla;

    async fn conectar_o_saltar() -> Option<(
        RepositorioGastosPostgres,
        RepositorioRegistroCambiosPostgres,
        PgPool,
    )> {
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

        // Un pool aparte, solo para preparar los datos de la prueba
        // (insertar usuarios/grupos) y para los UPDATE/DELETE directos que
        // prueban el trigger — las implementaciones reales no exponen su
        // pool interno.
        let pool_de_prueba = PgPool::connect(&url)
            .await
            .expect("no se pudo abrir el pool de prueba");

        let gastos = RepositorioGastosPostgres::conectar(&url)
            .await
            .expect("no se pudo conectar ni migrar Postgres");
        let cambios = RepositorioRegistroCambiosPostgres::nuevo(
            PgPool::connect(&url)
                .await
                .expect("no se pudo abrir el pool de cambios"),
        );

        sqlx::query("TRUNCATE TABLE usuarios CASCADE")
            .execute(&pool_de_prueba)
            .await
            .expect("no se pudo limpiar las tablas antes de la prueba");

        Some((gastos, cambios, pool_de_prueba))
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

    fn gasto_de_prueba(
        id: &str,
        grupo_id: &str,
        pagador_id: &str,
        monto: rust_decimal::Decimal,
    ) -> GastoGrupo {
        GastoGrupo {
            id: id.to_string(),
            grupo_id: grupo_id.to_string(),
            autor_id: pagador_id.to_string(),
            concepto: "Cena".to_string(),
            monto,
            fecha: "2026-11-11".to_string(),
            pagador_id: pagador_id.to_string(),
            tipo_regla: TipoRegla::Iguales,
            fecha_alta: "2026-11-11T12:00:00+00:00".to_string(),
        }
    }

    #[tokio::test]
    #[serial]
    async fn leer_cambios_respeta_orden_y_cursor() {
        let Some((gastos, cambios, pool_de_prueba)) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&pool_de_prueba, "ana").await;
        insertar_grupo(&pool_de_prueba, "g-1", "ana").await;

        for n in 1..=3 {
            let id = format!("e-{n}");
            let gasto = gasto_de_prueba(&id, "g-1", "ana", dec!(10.00));
            let partes = vec![ParteGasto {
                usuario_id: "ana".to_string(),
                valor_indicado: None,
                monto_final: dec!(10.00),
                con_residuo: false,
            }];
            gastos
                .registrar_idempotente("ana", &format!("clave-{n}"), "huella", &gasto, &partes)
                .await
                .expect("no se pudo registrar");
        }

        let primera_pagina = cambios
            .leer_cambios("ana", 0, 2)
            .await
            .expect("no se pudo leer");
        assert_eq!(primera_pagina.cambios.len(), 2);
        assert!(primera_pagina.hay_mas);
        assert!(primera_pagina.cambios[0].posicion < primera_pagina.cambios[1].posicion);

        let segunda_pagina = cambios
            .leer_cambios("ana", primera_pagina.cursor, 2)
            .await
            .expect("no se pudo leer");
        assert_eq!(segunda_pagina.cambios.len(), 1);
        assert!(!segunda_pagina.hay_mas);
    }

    #[tokio::test]
    #[serial]
    async fn un_lote_de_cien_indica_hay_mas() {
        let Some((gastos, cambios, pool_de_prueba)) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&pool_de_prueba, "ana").await;
        insertar_grupo(&pool_de_prueba, "g-1", "ana").await;

        for n in 1..=101 {
            let id = format!("e-{n}");
            let gasto = gasto_de_prueba(&id, "g-1", "ana", dec!(10.00));
            let partes = vec![ParteGasto {
                usuario_id: "ana".to_string(),
                valor_indicado: None,
                monto_final: dec!(10.00),
                con_residuo: false,
            }];
            gastos
                .registrar_idempotente("ana", &format!("clave-{n}"), "huella", &gasto, &partes)
                .await
                .expect("no se pudo registrar");
        }

        let lote = cambios
            .leer_cambios("ana", 0, 100)
            .await
            .expect("no se pudo leer");

        assert_eq!(lote.cambios.len(), 100);
        assert!(lote.hay_mas);
    }

    #[tokio::test]
    #[serial]
    async fn un_usuario_nunca_ve_cambios_de_otro() {
        let Some((gastos, cambios, pool_de_prueba)) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&pool_de_prueba, "ana").await;
        insertar_usuario(&pool_de_prueba, "beto").await;
        insertar_grupo(&pool_de_prueba, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana", dec!(20.00));
        let partes = vec![
            ParteGasto {
                usuario_id: "ana".to_string(),
                valor_indicado: None,
                monto_final: dec!(10.00),
                con_residuo: false,
            },
            ParteGasto {
                usuario_id: "beto".to_string(),
                valor_indicado: None,
                monto_final: dec!(10.00),
                con_residuo: false,
            },
        ];
        gastos
            .registrar_idempotente("ana", "clave-1", "huella", &gasto, &partes)
            .await
            .expect("no se pudo registrar");

        let cambios_ana = cambios
            .leer_cambios("ana", 0, 10)
            .await
            .expect("no se pudo leer");
        let cambios_beto = cambios
            .leer_cambios("beto", 0, 10)
            .await
            .expect("no se pudo leer");

        assert_eq!(cambios_ana.cambios.len(), 1);
        assert_eq!(cambios_beto.cambios.len(), 1);
        assert_ne!(cambios_ana.cambios[0].id, cambios_beto.cambios[0].id);
    }

    #[tokio::test]
    #[serial]
    async fn un_excluido_de_la_division_no_recibe_evento() {
        let Some((gastos, cambios, pool_de_prueba)) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&pool_de_prueba, "ana").await;
        insertar_usuario(&pool_de_prueba, "beto").await;
        insertar_usuario(&pool_de_prueba, "carla").await;
        insertar_grupo(&pool_de_prueba, "g-1", "ana").await;

        // Carla es miembro del grupo pero no participa de este gasto en
        // particular: no debe aparecer en `partes`.
        let gasto = gasto_de_prueba("e-1", "g-1", "ana", dec!(20.00));
        let partes = vec![
            ParteGasto {
                usuario_id: "ana".to_string(),
                valor_indicado: None,
                monto_final: dec!(10.00),
                con_residuo: false,
            },
            ParteGasto {
                usuario_id: "beto".to_string(),
                valor_indicado: None,
                monto_final: dec!(10.00),
                con_residuo: false,
            },
        ];
        gastos
            .registrar_idempotente("ana", "clave-1", "huella", &gasto, &partes)
            .await
            .expect("no se pudo registrar");

        let cambios_carla = cambios
            .leer_cambios("carla", 0, 10)
            .await
            .expect("no se pudo leer");

        assert_eq!(cambios_carla.cambios.len(), 0);
    }

    #[tokio::test]
    #[serial]
    async fn un_update_o_delete_directo_es_rechazado() {
        let Some((gastos, _cambios, pool_de_prueba)) = conectar_o_saltar().await else {
            return;
        };
        insertar_usuario(&pool_de_prueba, "ana").await;
        insertar_grupo(&pool_de_prueba, "g-1", "ana").await;

        let gasto = gasto_de_prueba("e-1", "g-1", "ana", dec!(10.00));
        let partes = vec![ParteGasto {
            usuario_id: "ana".to_string(),
            valor_indicado: None,
            monto_final: dec!(10.00),
            con_residuo: false,
        }];
        gastos
            .registrar_idempotente("ana", "clave-1", "huella", &gasto, &partes)
            .await
            .expect("no se pudo registrar");

        let error_update =
            sqlx::query("UPDATE registro_cambios SET tipo = 'otro' WHERE usuario_id = 'ana'")
                .execute(&pool_de_prueba)
                .await
                .unwrap_err();
        assert!(error_update.to_string().contains("solo-inserción"));

        let error_delete = sqlx::query("DELETE FROM registro_cambios WHERE usuario_id = 'ana'")
            .execute(&pool_de_prueba)
            .await
            .unwrap_err();
        assert!(error_delete.to_string().contains("solo-inserción"));
    }
}
