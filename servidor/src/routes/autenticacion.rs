use std::sync::Arc;

use axum::{
    extract::FromRequestParts,
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
};

use crate::aplicacion::puertos::ErrorToken;

use super::{EstadoServidor, error::ErrorHttp};

/// Identidad del usuario autenticado.
///
/// Si este extractor llega al handler significa que:
/// - existe Authorization;
/// - utiliza Bearer;
/// - el token es válido;
/// - el token no está vencido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsuarioAutenticado {
    pub usuario_id: String,
}

/// Extractor reutilizable para rutas protegidas.
///
/// Espera exactamente un encabezado:
///
/// Authorization: Bearer <token>
impl FromRequestParts<Arc<EstadoServidor>> for UsuarioAutenticado {
    type Rejection = ErrorHttp;

    async fn from_request_parts(
        parts: &mut Parts,
        estado: &Arc<EstadoServidor>,
    ) -> Result<Self, Self::Rejection> {
        // Primero verificamos que exista Authorization.
        let encabezado = parts.headers.get(AUTHORIZATION).ok_or_else(|| {
            ErrorHttp::nuevo(
                StatusCode::UNAUTHORIZED,
                "token_ausente",
                "Se requiere un token de acceso.",
                None,
            )
        })?;

        // Un header que ni siquiera puede interpretarse
        // como texto se considera inválido.
        let encabezado = encabezado.to_str().map_err(|_| {
            ErrorHttp::nuevo(
                StatusCode::UNAUTHORIZED,
                "token_invalido",
                "El token de acceso no es válido.",
                None,
            )
        })?;

        // Separamos:
        //
        // Bearer <token>
        let Some((esquema, token)) = encabezado.split_once(' ') else {
            return Err(ErrorHttp::nuevo(
                StatusCode::UNAUTHORIZED,
                "token_invalido",
                "El token de acceso no es válido.",
                None,
            ));
        };

        let token = token.trim();

        if esquema != "Bearer" || token.is_empty() {
            return Err(ErrorHttp::nuevo(
                StatusCode::UNAUTHORIZED,
                "token_invalido",
                "El token de acceso no es válido.",
                None,
            ));
        }

        // La verificación real queda detrás del puerto.
        // Aquí no conocemos JWT ni su secreto.
        let identidad = estado
            .tokens
            .verificar(token, &estado.reloj.ahora())
            .map_err(mapear_error_token)?;

        Ok(Self {
            usuario_id: identidad.usuario_id,
        })
    }
}

/// Traduce los errores del emisor/verificador
/// de tokens al contrato HTTP.
fn mapear_error_token(error: ErrorToken) -> ErrorHttp {
    match error {
        ErrorToken::Invalido => ErrorHttp::nuevo(
            StatusCode::UNAUTHORIZED,
            "token_invalido",
            "El token de acceso no es válido.",
            None,
        ),

        ErrorToken::Vencido => ErrorHttp::nuevo(
            StatusCode::UNAUTHORIZED,
            "token_vencido",
            "El token de acceso está vencido.",
            None,
        ),

        ErrorToken::Interno => ErrorHttp::interno(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        extract::FromRequestParts,
        http::{Request, StatusCode, header::AUTHORIZATION},
        response::IntoResponse,
    };

    use crate::aplicacion::{
        fakes::{
            EmisorTokensFalso, GeneradorIdsFalso, HasherContrasenasFalso, RelojFalso,
            RepositorioAmistadesFalso, RepositorioGastosFalso, RepositorioGruposFalso,
            RepositorioMiembrosFalso, RepositorioRegistroCambiosFalso, RepositorioUsuariosMemoria,
        },
        puertos::EmisorTokens,
    };

    use super::*;

    /// Construye el estado mínimo necesario
    /// para probar el extractor.
    fn estado_con(tokens: Arc<EmisorTokensFalso>, ahora: &str) -> Arc<EstadoServidor> {
        Arc::new(EstadoServidor {
            repositorio: Arc::new(RepositorioUsuariosMemoria::nuevo()),

            amistades: Arc::new(RepositorioAmistadesFalso::nuevo()),

            grupos: Arc::new(RepositorioGruposFalso::nuevo()),

            miembros: Arc::new(RepositorioMiembrosFalso::nuevo()),

            gastos: Arc::new(RepositorioGastosFalso::nuevo()),

            cambios: Arc::new(RepositorioRegistroCambiosFalso::nuevo()),

            hasher: Arc::new(HasherContrasenasFalso::nuevo()),

            tokens,

            reloj: Arc::new(RelojFalso::nuevo(ahora)),

            generador_ids: Arc::new(GeneradorIdsFalso::nuevo(vec![])),
        })
    }

    #[tokio::test]
    async fn rechaza_peticion_sin_token() {
        let tokens = Arc::new(EmisorTokensFalso::nuevo(60));

        let estado = estado_con(tokens, "2026-11-07T15:00:00Z");

        let peticion = Request::builder().body(()).unwrap();

        let (mut partes, _) = peticion.into_parts();

        let error = UsuarioAutenticado::from_request_parts(&mut partes, &estado)
            .await
            .unwrap_err();

        assert_eq!(error.into_response().status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn acepta_un_token_valido() {
        let tokens = Arc::new(EmisorTokensFalso::nuevo(60));

        let emitido = tokens.emitir("usuario-1", "2026-11-07T15:00:00Z").unwrap();

        let estado = estado_con(tokens, "2026-11-07T15:30:00Z");

        let peticion = Request::builder()
            .header(AUTHORIZATION, format!("Bearer {}", emitido.token))
            .body(())
            .unwrap();

        let (mut partes, _) = peticion.into_parts();

        let usuario = UsuarioAutenticado::from_request_parts(&mut partes, &estado)
            .await
            .unwrap();

        assert_eq!(usuario.usuario_id, "usuario-1");
    }

    #[tokio::test]
    async fn rechaza_token_alterado() {
        let tokens = Arc::new(EmisorTokensFalso::nuevo(60));

        let estado = estado_con(tokens, "2026-11-07T15:30:00Z");

        let peticion = Request::builder()
            .header(AUTHORIZATION, "Bearer token-alterado")
            .body(())
            .unwrap();

        let (mut partes, _) = peticion.into_parts();

        let error = UsuarioAutenticado::from_request_parts(&mut partes, &estado)
            .await
            .unwrap_err();

        assert_eq!(error.into_response().status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn rechaza_token_vencido() {
        let tokens = Arc::new(EmisorTokensFalso::nuevo(1));

        let emitido = tokens.emitir("usuario-1", "2026-11-07T15:00:00Z").unwrap();

        let estado = estado_con(tokens, "2026-11-07T15:01:00Z");

        let peticion = Request::builder()
            .header(AUTHORIZATION, format!("Bearer {}", emitido.token))
            .body(())
            .unwrap();

        let (mut partes, _) = peticion.into_parts();

        let error = UsuarioAutenticado::from_request_parts(&mut partes, &estado)
            .await
            .unwrap_err();

        assert_eq!(error.into_response().status(), StatusCode::UNAUTHORIZED);
    }
}
