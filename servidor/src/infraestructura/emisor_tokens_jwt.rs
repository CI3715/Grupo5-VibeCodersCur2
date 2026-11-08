use chrono::{DateTime, Duration, SecondsFormat, Utc};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::aplicacion::puertos::{EmisorTokens, ErrorToken, IdentidadToken, TokenEmitido};

const VARIABLE_SECRETO: &str = "JWT_SECRETO";
const VARIABLE_VIGENCIA: &str = "JWT_VIGENCIA_MINUTOS";
const VIGENCIA_POR_DEFECTO_MINUTOS: i64 = 60;
/// 32 bytes, el largo de la firma HS256.
const LARGO_MINIMO_SECRETO: usize = 32;

/// Errores de configuracion al arrancar el servidor.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorConfiguracionJwt {
    #[error("Falta la variable de entorno JWT_SECRETO.")]
    SecretoAusente,
    #[error("JWT_SECRETO debe tener al menos {minimo} caracteres.")]
    SecretoCorto { minimo: usize },
    #[error("JWT_VIGENCIA_MINUTOS debe ser un número entero de minutos mayor que 0.")]
    VigenciaInvalida,
}

/// Datos del token: solo el usuario y las fechas.
#[derive(Debug, Serialize, Deserialize)]
struct Reclamos {
    sub: String,
    iat: i64,
    exp: i64,
}

/// JWT firmado con HS256. El vencimiento se compara con el `ahora` del puerto.
pub struct EmisorTokensJwt {
    clave_firma: EncodingKey,
    clave_verificacion: DecodingKey,
    validacion: Validation,
    vigencia: Duration,
}

impl EmisorTokensJwt {
    pub fn nuevo(secreto: &str, vigencia_minutos: i64) -> Result<Self, ErrorConfiguracionJwt> {
        if secreto.len() < LARGO_MINIMO_SECRETO {
            return Err(ErrorConfiguracionJwt::SecretoCorto {
                minimo: LARGO_MINIMO_SECRETO,
            });
        }
        let vigencia = Some(vigencia_minutos)
            .filter(|minutos| *minutos > 0)
            .and_then(Duration::try_minutes)
            .ok_or(ErrorConfiguracionJwt::VigenciaInvalida)?;

        // Solo HS256; el vencimiento lo revisa `verificar`
        let mut validacion = Validation::new(Algorithm::HS256);
        validacion.validate_exp = false;
        validacion.set_required_spec_claims(&["exp", "sub"]);

        Ok(Self {
            clave_firma: EncodingKey::from_secret(secreto.as_bytes()),
            clave_verificacion: DecodingKey::from_secret(secreto.as_bytes()),
            validacion,
            vigencia,
        })
    }

    /// Lee JWT_SECRETO y JWT_VIGENCIA_MINUTOS (60 si no esta).
    pub fn desde_entorno() -> Result<Self, ErrorConfiguracionJwt> {
        Self::desde_variables(|nombre| std::env::var(nombre).ok())
    }

    fn desde_variables(
        leer: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ErrorConfiguracionJwt> {
        let secreto = leer(VARIABLE_SECRETO).ok_or(ErrorConfiguracionJwt::SecretoAusente)?;
        let vigencia = match leer(VARIABLE_VIGENCIA) {
            Some(texto) => texto
                .trim()
                .parse()
                .map_err(|_| ErrorConfiguracionJwt::VigenciaInvalida)?,
            None => VIGENCIA_POR_DEFECTO_MINUTOS,
        };

        Self::nuevo(&secreto, vigencia)
    }
}

fn leer_momento(texto: &str) -> Result<DateTime<Utc>, ErrorToken> {
    DateTime::parse_from_rfc3339(texto)
        .map(|momento| momento.with_timezone(&Utc))
        .map_err(|_| ErrorToken::Interno)
}

impl EmisorTokens for EmisorTokensJwt {
    fn emitir(&self, usuario_id: &str, ahora: &str) -> Result<TokenEmitido, ErrorToken> {
        let ahora = leer_momento(ahora)?;
        let vence_en = ahora
            .checked_add_signed(self.vigencia)
            .ok_or(ErrorToken::Interno)?;

        let reclamos = Reclamos {
            sub: usuario_id.to_string(),
            iat: ahora.timestamp(),
            exp: vence_en.timestamp(),
        };
        let token = encode(&Header::new(Algorithm::HS256), &reclamos, &self.clave_firma)
            .map_err(|_| ErrorToken::Interno)?;

        Ok(TokenEmitido {
            token,
            vence_en: vence_en.to_rfc3339_opts(SecondsFormat::Secs, true),
        })
    }

    /// Primero la firma: un token alterado da Invalido aunque este vencido.
    fn verificar(&self, token: &str, ahora: &str) -> Result<IdentidadToken, ErrorToken> {
        let ahora = leer_momento(ahora)?;
        let reclamos = decode::<Reclamos>(token, &self.clave_verificacion, &self.validacion)
            .map_err(|_| ErrorToken::Invalido)?
            .claims;

        if ahora.timestamp() >= reclamos.exp {
            return Err(ErrorToken::Vencido);
        }

        Ok(IdentidadToken {
            usuario_id: reclamos.sub,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRETO: &str = "secreto-de-prueba-con-32-caracteres!";
    const EMITIDO: &str = "2026-11-07T12:00:00Z";

    fn emisor(vigencia_minutos: i64) -> EmisorTokensJwt {
        EmisorTokensJwt::nuevo(SECRETO, vigencia_minutos).unwrap()
    }

    fn partes(token: &str) -> Vec<&str> {
        token.split('.').collect()
    }

    #[test]
    fn emite_un_token_que_se_verifica_con_el_usuario() {
        let tokens = emisor(60);

        let emitido = tokens.emitir("usuario-1", EMITIDO).unwrap();

        assert_eq!(emitido.vence_en, "2026-11-07T13:00:00Z");
        assert_eq!(partes(&emitido.token).len(), 3);
        let identidad = tokens
            .verificar(&emitido.token, "2026-11-07T12:30:00Z")
            .unwrap();
        assert_eq!(identidad.usuario_id, "usuario-1");
    }

    #[test]
    fn rechaza_un_token_alterado() {
        let tokens = emisor(60);
        let token = tokens.emitir("usuario-1", EMITIDO).unwrap().token;
        let otro = tokens.emitir("usuario-2", EMITIDO).unwrap().token;
        let [cabecera, datos, firma] = partes(&token)[..] else {
            panic!("no es un JWT: {token}");
        };

        // Datos de otro usuario con la firma de este
        let otro_usuario = format!("{cabecera}.{}.{firma}", partes(&otro)[1]);
        // Firma cambiada
        let primera = if firma.starts_with('A') { 'B' } else { 'A' };
        let otra_firma = format!("{cabecera}.{datos}.{primera}{}", &firma[1..]);
        // Sin firma (alg none)
        let sin_firma = format!("eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.{datos}.");
        // Firmado con otro secreto
        let falsificado = EmisorTokensJwt::nuevo(&"x".repeat(32), 60)
            .unwrap()
            .emitir("usuario-1", EMITIDO)
            .unwrap()
            .token;

        for alterado in [
            otro_usuario,
            otra_firma,
            sin_firma,
            falsificado,
            "no-es-un-token".to_string(),
            String::new(),
        ] {
            assert_eq!(
                tokens.verificar(&alterado, "2026-11-07T12:30:00Z"),
                Err(ErrorToken::Invalido),
                "{alterado}"
            );
        }
    }

    #[test]
    fn rechaza_un_token_vencido() {
        let tokens = emisor(1);
        let token = tokens.emitir("usuario-1", EMITIDO).unwrap().token;

        assert!(tokens.verificar(&token, "2026-11-07T12:00:59Z").is_ok());
        for ahora in ["2026-11-07T12:01:00Z", "2026-11-08T12:00:00Z"] {
            assert_eq!(
                tokens.verificar(&token, ahora),
                Err(ErrorToken::Vencido),
                "{ahora}"
            );
        }
    }

    #[test]
    fn un_token_alterado_y_vencido_es_invalido() {
        let tokens = emisor(1);
        let token = tokens.emitir("usuario-1", EMITIDO).unwrap().token;
        let otro = tokens.emitir("usuario-2", EMITIDO).unwrap().token;
        let alterado = format!(
            "{}.{}.{}",
            partes(&token)[0],
            partes(&otro)[1],
            partes(&token)[2]
        );

        assert_eq!(
            tokens.verificar(&alterado, "2026-11-08T12:00:00Z"),
            Err(ErrorToken::Invalido)
        );
    }

    #[test]
    fn otro_emisor_con_el_mismo_secreto_lo_acepta() {
        // Sirve tras reiniciar el servidor
        let token = emisor(60).emitir("usuario-1", EMITIDO).unwrap().token;

        let identidad = emisor(60).verificar(&token, "2026-11-07T12:30:00Z");

        assert_eq!(identidad.unwrap().usuario_id, "usuario-1");
    }

    #[test]
    fn un_ahora_ilegible_es_error_interno() {
        let tokens = emisor(60);
        let token = tokens.emitir("usuario-1", EMITIDO).unwrap().token;

        assert_eq!(
            tokens.emitir("usuario-1", "ayer").unwrap_err(),
            ErrorToken::Interno
        );
        assert_eq!(
            tokens.verificar(&token, "2026-11-07").unwrap_err(),
            ErrorToken::Interno
        );
    }

    #[test]
    fn lee_secreto_y_vigencia_de_las_variables() {
        let variables = |secreto: Option<&str>, vigencia: Option<&str>| {
            EmisorTokensJwt::desde_variables(|nombre| match nombre {
                VARIABLE_SECRETO => secreto.map(str::to_string),
                VARIABLE_VIGENCIA => vigencia.map(str::to_string),
                _ => None,
            })
        };

        let tokens = variables(Some(SECRETO), Some(" 1 ")).unwrap();
        let emitido = tokens.emitir("usuario-1", EMITIDO).unwrap();
        assert_eq!(emitido.vence_en, "2026-11-07T12:01:00Z");
        // Mismo secreto: el token sirve en otro emisor
        assert!(
            emisor(60)
                .verificar(&emitido.token, "2026-11-07T12:00:30Z")
                .is_ok()
        );

        let por_defecto = variables(Some(SECRETO), None).unwrap();
        let emitido = por_defecto.emitir("usuario-1", EMITIDO).unwrap();
        assert_eq!(emitido.vence_en, "2026-11-07T13:00:00Z");
    }

    #[test]
    fn rechaza_una_configuracion_invalida() {
        let configurar = |secreto: Option<&str>, vigencia: Option<&str>| {
            EmisorTokensJwt::desde_variables(|nombre| match nombre {
                VARIABLE_SECRETO => secreto.map(str::to_string),
                VARIABLE_VIGENCIA => vigencia.map(str::to_string),
                _ => None,
            })
            .err()
        };

        assert_eq!(
            configurar(None, Some("60")),
            Some(ErrorConfiguracionJwt::SecretoAusente)
        );
        assert_eq!(
            configurar(Some("corto"), Some("60")),
            Some(ErrorConfiguracionJwt::SecretoCorto { minimo: 32 })
        );
        for vigencia in ["0", "-5", "una hora", "1.5", ""] {
            assert_eq!(
                configurar(Some(SECRETO), Some(vigencia)),
                Some(ErrorConfiguracionJwt::VigenciaInvalida),
                "{vigencia:?}"
            );
        }
        assert_eq!(
            EmisorTokensJwt::nuevo(SECRETO, i64::MAX).err(),
            Some(ErrorConfiguracionJwt::VigenciaInvalida)
        );
    }
}
