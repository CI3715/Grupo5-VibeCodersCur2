use std::fmt;

use chrono::NaiveDate;

use super::ErrorMovimiento;

/// Fecha sin hora. Viaja como "AAAA-MM-DD".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fecha(NaiveDate);

impl Fecha {
    pub fn desde_texto(texto: &str) -> Result<Fecha, ErrorMovimiento> {
        NaiveDate::parse_from_str(texto.trim(), "%Y-%m-%d")
            .map(Fecha)
            .map_err(|_| ErrorMovimiento::FechaInvalida {
                texto: texto.to_string(),
            })
    }
}

impl fmt::Display for Fecha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_y_escribe_aaaa_mm_dd() {
        let fecha = Fecha::desde_texto("2026-10-20").unwrap();

        assert_eq!(fecha.to_string(), "2026-10-20");
    }

    #[test]
    fn rechaza_textos_que_no_son_fechas() {
        for invalida in ["", "hoy", "20/10/2026", "2026-13-01", "2026-02-30"] {
            assert_eq!(
                Fecha::desde_texto(invalida),
                Err(ErrorMovimiento::FechaInvalida {
                    texto: invalida.to_string()
                }),
                "deberia rechazar {invalida:?}"
            );
        }
    }

    #[test]
    fn se_ordenan_por_dia() {
        let ayer = Fecha::desde_texto("2026-10-19").unwrap();
        let hoy = Fecha::desde_texto("2026-10-20").unwrap();

        assert!(ayer < hoy);
    }
}
