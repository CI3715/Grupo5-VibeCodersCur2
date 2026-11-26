use thiserror::Error;

use crate::aplicacion::puertos::{
    Cambio, ErrorRepositorioRegistroCambios, RepositorioRegistroCambios,
};

/// Resultado que devuelve el caso de uso.
///
/// La API lo expondrá como:
/// { eventos, cursor, hay_mas }
#[derive(Debug)]
pub struct ResultadoObtenerCambios {
    pub eventos: Vec<Cambio>,
    pub cursor: i64,
    pub hay_mas: bool,
}

/// Errores controlados de GET /cambios.
#[derive(Debug, Error)]
pub enum ErrorObtenerCambios {
    #[error("El cursor no es válido.")]
    CursorInvalido,

    #[error("El límite debe estar entre 1 y 100.")]
    LimiteInvalido,

    #[error("No se pudieron obtener los cambios.")]
    Repositorio(#[from] ErrorRepositorioRegistroCambios),
}

/// Obtiene exclusivamente los eventos pertenecientes
/// al usuario autenticado.
///
/// La aplicación nunca recibe un usuario_id desde HTTP:
/// ese identificador viene de la sesión validada.
pub struct ObtenerCambios<'a, R>
where
    R: RepositorioRegistroCambios + ?Sized,
{
    repositorio: &'a R,
}

impl<'a, R> ObtenerCambios<'a, R>
where
    R: RepositorioRegistroCambios + ?Sized,
{
    pub fn nuevo(repositorio: &'a R) -> Self {
        Self { repositorio }
    }

    pub async fn ejecutar(
        &self,
        usuario_id: &str,
        desde: i64,
        limite: u32,
    ) -> Result<ResultadoObtenerCambios, ErrorObtenerCambios> {
        // Los cursores válidos comienzan en 0.
        if desde < 0 {
            return Err(ErrorObtenerCambios::CursorInvalido);
        }

        // El contrato permite lotes de máximo 100.
        if limite == 0 || limite > 100 {
            return Err(ErrorObtenerCambios::LimiteInvalido);
        }

        let lote = self
            .repositorio
            .leer_cambios(usuario_id, desde, limite)
            .await?;

        Ok(ResultadoObtenerCambios {
            eventos: lote.cambios,
            cursor: lote.cursor,
            hay_mas: lote.hay_mas,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;
    use serde_json::json;

    use crate::aplicacion::puertos::{
        Cambio, ErrorRepositorioRegistroCambios, LoteCambios, RepositorioRegistroCambios,
    };

    use super::*;

    /// Espía que permite comprobar exactamente
    /// qué usuario, cursor y límite recibe el repositorio.
    struct RepositorioCambiosEspia {
        llamada: Mutex<Option<(String, i64, u32)>>,
    }

    impl RepositorioCambiosEspia {
        fn nuevo() -> Self {
            Self {
                llamada: Mutex::new(None),
            }
        }
    }

    #[async_trait]
    impl RepositorioRegistroCambios for RepositorioCambiosEspia {
        async fn leer_cambios(
            &self,
            usuario_id: &str,
            desde: i64,
            limite: u32,
        ) -> Result<LoteCambios, ErrorRepositorioRegistroCambios> {
            *self.llamada.lock().unwrap() = Some((usuario_id.to_string(), desde, limite));

            Ok(LoteCambios {
                cambios: vec![Cambio {
                    id: "evento-1".to_string(),

                    posicion: 8,

                    tipo: "ParteDeGastoDeGrupo".to_string(),

                    datos: json!({
                        "grupo_id": "grupo-1",
                        "grupo_nombre": "Viaje",
                        "gasto_id": "gasto-1",
                        "concepto": "Hotel",
                        "fecha": "2026-11-20",
                        "moneda": "USD",
                        "monto": "33.33",
                        "con_residuo": false
                    }),

                    creado_en: "2026-11-20T12:00:00Z".to_string(),
                }],

                cursor: 8,
                hay_mas: true,
            })
        }
    }

    #[tokio::test]
    async fn usa_exclusivamente_el_usuario_autenticado() {
        let repositorio = RepositorioCambiosEspia::nuevo();

        let caso = ObtenerCambios::nuevo(&repositorio);

        caso.ejecutar("usuario-beto", 5, 100).await.unwrap();

        let llamada = repositorio.llamada.lock().unwrap().clone().unwrap();

        assert_eq!(llamada, ("usuario-beto".to_string(), 5, 100,));
    }

    #[tokio::test]
    async fn conserva_cursor_y_hay_mas_del_repositorio() {
        let repositorio = RepositorioCambiosEspia::nuevo();

        let caso = ObtenerCambios::nuevo(&repositorio);

        let resultado = caso.ejecutar("usuario-beto", 5, 100).await.unwrap();

        assert_eq!(resultado.eventos.len(), 1);

        assert_eq!(resultado.cursor, 8);

        assert!(resultado.hay_mas);

        assert_eq!(resultado.eventos[0].tipo, "ParteDeGastoDeGrupo");

        assert_eq!(resultado.eventos[0].datos["monto"], "33.33");
    }

    #[tokio::test]
    async fn rechaza_cursor_negativo_antes_del_repositorio() {
        let repositorio = RepositorioCambiosEspia::nuevo();

        let caso = ObtenerCambios::nuevo(&repositorio);

        let resultado = caso.ejecutar("usuario-beto", -1, 100).await;

        assert!(matches!(
            resultado,
            Err(ErrorObtenerCambios::CursorInvalido)
        ));

        // El repositorio ni siquiera debe
        // haber sido consultado.
        assert!(repositorio.llamada.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn rechaza_limite_superior_a_100() {
        let repositorio = RepositorioCambiosEspia::nuevo();

        let caso = ObtenerCambios::nuevo(&repositorio);

        let resultado = caso.ejecutar("usuario-beto", 0, 101).await;

        assert!(matches!(
            resultado,
            Err(ErrorObtenerCambios::LimiteInvalido)
        ));

        assert!(repositorio.llamada.lock().unwrap().is_none());
    }
}
