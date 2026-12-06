//! Dirección del servidor, en un solo lugar (Entrega 10).
//!
//! Orden: `SERVER_URL` al ejecutar (para pruebas locales y dos instancias),
//! luego `CUENTAS_CLARAS_SERVIDOR` fijada al compilar (los instaladores del
//! release apuntan así al servidor desplegado). Sin ninguna de las dos, una
//! compilación de desarrollo usa localhost y una `--release` el servidor de
//! Render, para que un instalador nunca quede apuntando a localhost.

use std::time::Duration;

/// Variable que se lee al ejecutar. La de build (`CUENTAS_CLARAS_SERVIDOR`)
/// va escrita en `option_env!`, que solo acepta un literal.
pub const VARIABLE_EJECUCION: &str = "SERVER_URL";
pub const URL_DESARROLLO: &str = "http://127.0.0.1:8000";
/// Render + Neon (docs/adr/0005-proveedor-de-despliegue-del-servidor.md).
pub const URL_PRODUCCION: &str = "https://cuentas-claras-servidor-qv0n.onrender.com";

/// El plan gratis de Render duerme el servidor: la primera petición puede
/// tardar 50 s o más. La conexión sí es rápida, así que el aviso de "sin
/// conexión" sigue saliendo enseguida cuando no hay red.
pub const TIEMPO_LIMITE: Duration = Duration::from_secs(70);
pub const TIEMPO_CONEXION: Duration = Duration::from_secs(5);

/// URL base sin `/` al final.
pub fn url_servidor() -> String {
    elegir(
        std::env::var(VARIABLE_EJECUCION).ok(),
        option_env!("CUENTAS_CLARAS_SERVIDOR"),
        if cfg!(debug_assertions) {
            URL_DESARROLLO
        } else {
            URL_PRODUCCION
        },
    )
}

fn elegir(ejecucion: Option<String>, build: Option<&str>, por_defecto: &str) -> String {
    let limpia = |url: &str| {
        let url = url.trim().trim_end_matches('/');
        (!url.is_empty()).then(|| url.to_string())
    };
    ejecucion
        .as_deref()
        .and_then(limpia)
        .or_else(|| build.and_then(limpia))
        .unwrap_or_else(|| por_defecto.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_variable_de_ejecucion_gana_a_la_de_build() {
        assert_eq!(
            elegir(
                Some("http://otra:9000/".into()),
                Some("https://x.onrender.com"),
                URL_DESARROLLO
            ),
            "http://otra:9000"
        );
    }

    #[test]
    fn sin_variable_de_ejecucion_usa_la_de_build() {
        assert_eq!(
            elegir(None, Some(" https://x.onrender.com/ "), URL_DESARROLLO),
            "https://x.onrender.com"
        );
        assert_eq!(
            elegir(
                Some("  ".into()),
                Some("https://x.onrender.com"),
                URL_DESARROLLO
            ),
            "https://x.onrender.com"
        );
    }

    #[test]
    fn sin_ninguna_usa_la_de_por_defecto() {
        assert_eq!(elegir(None, None, URL_DESARROLLO), URL_DESARROLLO);
        assert_eq!(elegir(None, Some(""), URL_PRODUCCION), URL_PRODUCCION);
    }

    #[test]
    fn produccion_va_por_https() {
        assert!(URL_PRODUCCION.starts_with("https://"));
    }
}
