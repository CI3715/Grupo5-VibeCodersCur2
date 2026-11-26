use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

use crate::aplicacion::casos_uso::{ErrorObtenerCambios, ObtenerCambios};

use super::{EstadoServidor, autenticacion::UsuarioAutenticado, error::ErrorHttp};

/// Query de GET /cambios.
///
/// Se reciben como String para controlar nosotros mismos
/// los errores y mantener el formato uniforme de la API.
#[derive(Debug, Deserialize)]
pub struct ConsultaCambios {
    pub desde: Option<String>,
    pub limite: Option<String>,
}

/// Evento remoto que descarga la aplicación.
#[derive(Debug, Serialize)]
pub struct RespuestaEventoCambio {
    pub id: String,
    pub posicion: i64,
    pub tipo: String,
    pub datos: serde_json::Value,
}

/// Respuesta paginada de GET /cambios.
#[derive(Debug, Serialize)]
pub struct RespuestaCambios {
    pub eventos: Vec<RespuestaEventoCambio>,

    pub cursor: i64,
    pub hay_mas: bool,
}

/// GET /cambios?desde=<cursor>&limite=<limite>
///
/// `usuario_id` nunca viene del cliente.
/// Se obtiene exclusivamente del token autenticado.
pub async fn obtener_cambios(
    State(estado): State<Arc<EstadoServidor>>,
    autenticado: UsuarioAutenticado,
    Query(query): Query<ConsultaCambios>,
) -> Result<Json<RespuestaCambios>, ErrorHttp> {
    let desde = parsear_cursor(query.desde.as_deref())?;

    let limite = parsear_limite(query.limite.as_deref())?;

    let caso = ObtenerCambios::nuevo(estado.cambios.as_ref());

    let resultado = caso
        .ejecutar(&autenticado.usuario_id, desde, limite)
        .await
        .map_err(mapear_error_obtener_cambios)?;

    Ok(Json(RespuestaCambios {
        eventos: resultado
            .eventos
            .into_iter()
            .map(|evento| RespuestaEventoCambio {
                id: evento.id,
                posicion: evento.posicion,
                tipo: evento.tipo,
                datos: evento.datos,
            })
            .collect(),

        cursor: resultado.cursor,

        hay_mas: resultado.hay_mas,
    }))
}

/// Si no se especifica `desde`, se empieza desde 0.
fn parsear_cursor(valor: Option<&str>) -> Result<i64, ErrorHttp> {
    let Some(valor) = valor else {
        return Ok(0);
    };

    let cursor = valor.parse::<i64>().map_err(|_| {
        ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "cursor_invalido",
            "El cursor no es válido.",
            Some("desde"),
        )
    })?;

    if cursor < 0 {
        return Err(ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "cursor_invalido",
            "El cursor no es válido.",
            Some("desde"),
        ));
    }

    Ok(cursor)
}

/// Por defecto pedimos 100.
/// Nunca permitimos superar el máximo contractual.
fn parsear_limite(valor: Option<&str>) -> Result<u32, ErrorHttp> {
    let Some(valor) = valor else {
        return Ok(100);
    };

    let limite = valor.parse::<u32>().map_err(|_| {
        ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "limite_invalido",
            "El límite debe estar entre 1 y 100.",
            Some("limite"),
        )
    })?;

    if limite == 0 || limite > 100 {
        return Err(ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "limite_invalido",
            "El límite debe estar entre 1 y 100.",
            Some("limite"),
        ));
    }

    Ok(limite)
}

fn mapear_error_obtener_cambios(error: ErrorObtenerCambios) -> ErrorHttp {
    match error {
        ErrorObtenerCambios::CursorInvalido => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "cursor_invalido",
            "El cursor no es válido.",
            Some("desde"),
        ),

        ErrorObtenerCambios::LimiteInvalido => ErrorHttp::nuevo(
            StatusCode::BAD_REQUEST,
            "limite_invalido",
            "El límite debe estar entre 1 y 100.",
            Some("limite"),
        ),

        ErrorObtenerCambios::Repositorio(_) => ErrorHttp::interno(),
    }
}

#[cfg(test)]
mod tests {
    use axum::{body::to_bytes, response::IntoResponse};
    use serde_json::Value;

    use super::*;

    #[test]
    fn desde_ausente_empieza_en_cero() {
        assert_eq!(parsear_cursor(None).unwrap(), 0);
    }

    #[tokio::test]
    async fn cursor_negativo_devuelve_400() {
        let error = parsear_cursor(Some("-1")).unwrap_err();

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "cursor_invalido");

        assert_eq!(json["campo"], "desde");
    }

    #[tokio::test]
    async fn cursor_no_numerico_devuelve_400() {
        let error = parsear_cursor(Some("abc")).unwrap_err();

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "cursor_invalido");
    }

    #[test]
    fn limite_ausente_usa_100() {
        assert_eq!(parsear_limite(None).unwrap(), 100);
    }

    #[test]
    fn limite_100_es_valido() {
        assert_eq!(parsear_limite(Some("100")).unwrap(), 100);
    }

    #[tokio::test]
    async fn limite_mayor_a_100_devuelve_400() {
        let error = parsear_limite(Some("101")).unwrap_err();

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);

        let cuerpo = to_bytes(respuesta.into_body(), usize::MAX).await.unwrap();

        let json: Value = serde_json::from_slice(&cuerpo).unwrap();

        assert_eq!(json["codigo"], "limite_invalido");

        assert_eq!(json["campo"], "limite");
    }

    #[tokio::test]
    async fn limite_cero_devuelve_400() {
        let error = parsear_limite(Some("0")).unwrap_err();

        let respuesta = error.into_response();

        assert_eq!(respuesta.status(), StatusCode::BAD_REQUEST);
    }

    #[test]
    fn respuesta_cambios_respeta_contrato_http() {
        let respuesta = RespuestaCambios {
            eventos: vec![RespuestaEventoCambio {
                id: "evento-1".to_string(),
                posicion: 1,
                tipo: "ParteDeGastoDeGrupo".to_string(),

                datos: serde_json::json!({
                    "grupo_id": "grupo-1",
                    "grupo_nombre": "Viaje",
                    "gasto_id": "gasto-1",
                    "concepto": "Hotel",
                    "fecha": "2026-11-22",
                    "moneda": "USD",
                    "monto": "50.00",
                    "con_residuo": false
                }),
            }],

            cursor: 1,
            hay_mas: false,
        };

        let json = serde_json::to_value(respuesta).unwrap();

        assert_eq!(json["cursor"], 1);

        assert_eq!(json["hay_mas"], false);

        assert_eq!(json["eventos"][0]["id"], "evento-1");

        assert_eq!(json["eventos"][0]["posicion"], 1);

        assert_eq!(json["eventos"][0]["tipo"], "ParteDeGastoDeGrupo");

        assert_eq!(json["eventos"][0]["datos"]["grupo_id"], "grupo-1");

        assert_eq!(json["eventos"][0]["datos"]["gasto_id"], "gasto-1");

        // Este campo no pertenece al contrato
        // público de GET /cambios.
        assert!(json["eventos"][0].get("creado_en").is_none());
    }
}
