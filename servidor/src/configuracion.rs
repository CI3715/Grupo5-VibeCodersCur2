//! Configuración de arranque leída del entorno: dirección de escucha y
//! tiempo de espera del pool de conexiones. Ver `servidor/.env.example`.

use std::time::Duration;

const VARIABLE_PUERTO: &str = "PORT";
/// Solo para desarrollo local: en Render (y en cualquier PaaS que la use)
/// la variable `PORT` siempre está definida.
const PUERTO_POR_DEFECTO: u16 = 8000;

/// Tiempo máximo para conseguir una conexión del pool antes de rendirse.
/// Neon, en el nivel gratuito, pone la base en reposo tras un rato sin
/// tráfico: la primera conexión después de dormir puede tardar bastante en
/// despertar, y un valor por defecto más corto haría caer el servidor al
/// arrancar justo cuando más lo necesitamos (antes de una demo).
pub const ESPERA_POOL: Duration = Duration::from_secs(60);

/// Puerto en el que escuchar. Render lo inyecta por la variable `PORT`; el
/// valor por defecto es solo para correr el servidor en una máquina local.
pub fn puerto_desde_entorno() -> u16 {
    puerto_desde_variables(|nombre| std::env::var(nombre).ok())
}

fn puerto_desde_variables(leer: impl Fn(&str) -> Option<String>) -> u16 {
    leer(VARIABLE_PUERTO)
        .and_then(|texto| texto.trim().parse().ok())
        .unwrap_or(PUERTO_POR_DEFECTO)
}

/// Dirección completa de escucha: siempre `0.0.0.0:<puerto>`. Nunca
/// `127.0.0.1`: Render solo enruta tráfico hacia `0.0.0.0`, y escuchar ahí
/// no tiene ninguna desventaja para correrlo en una máquina local.
pub fn direccion_de_escucha() -> String {
    format!("0.0.0.0:{}", puerto_desde_entorno())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usa_el_valor_por_defecto_si_no_hay_variable_de_entorno() {
        assert_eq!(puerto_desde_variables(|_| None), PUERTO_POR_DEFECTO);
    }

    #[test]
    fn usa_el_valor_de_la_variable_de_entorno_cuando_existe() {
        assert_eq!(puerto_desde_variables(|_| Some("3000".to_string())), 3000);
    }

    #[test]
    fn un_valor_invalido_cae_al_valor_por_defecto() {
        assert_eq!(
            puerto_desde_variables(|_| Some("no-es-un-numero".to_string())),
            PUERTO_POR_DEFECTO
        );
    }
}
