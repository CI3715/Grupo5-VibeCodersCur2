use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Moneda del catalogo: codigo (`USD`), nombre, simbolo y decimales. Una vez
/// creada no se puede modificar:
///
/// ```compile_fail
/// let mut usd = dominio::cambio::catalogo_de_fabrica()[1].clone();
/// usd.decimales = 4;
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Moneda {
    codigo: String,
    nombre: String,
    simbolo: String,
    decimales: u32,
}

pub const MAXIMO_DECIMALES: u32 = 8;

/// Errores al crear una moneda. `campo()` dice que campo falla.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorMoneda {
    #[error("«{codigo}» no es un código válido: debe tener de 3 a 5 letras (por ejemplo, COP).")]
    CodigoInvalido { codigo: String },
    #[error("Ya existe una moneda con el código «{codigo}».")]
    CodigoRepetido { codigo: String },
    #[error("El nombre de la moneda no puede estar vacío.")]
    NombreVacio,
    #[error("El símbolo de la moneda no puede estar vacío.")]
    SimboloVacio,
    #[error("Una moneda admite de 0 a {maximo} decimales.")]
    DemasiadosDecimales { maximo: u32 },
}

impl ErrorMoneda {
    pub fn campo(&self) -> &str {
        match self {
            ErrorMoneda::CodigoInvalido { .. } | ErrorMoneda::CodigoRepetido { .. } => "codigo",
            ErrorMoneda::NombreVacio => "nombre",
            ErrorMoneda::SimboloVacio => "simbolo",
            ErrorMoneda::DemasiadosDecimales { .. } => "decimales",
        }
    }
}

impl Moneda {
    /// Valida y crea una moneda propia. El codigo se pasa a mayusculas
    /// (" cop " queda "COP"). Que no se repita lo revisa `CrearMoneda`.
    pub fn nueva(
        codigo: &str,
        nombre: &str,
        simbolo: &str,
        decimales: u32,
    ) -> Result<Moneda, ErrorMoneda> {
        let codigo = codigo.trim().to_uppercase();
        let largo_valido = (3..=5).contains(&codigo.chars().count());
        if !largo_valido || !codigo.chars().all(|c| c.is_ascii_uppercase()) {
            return Err(ErrorMoneda::CodigoInvalido { codigo });
        }
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err(ErrorMoneda::NombreVacio);
        }
        let simbolo = simbolo.trim();
        if simbolo.is_empty() {
            return Err(ErrorMoneda::SimboloVacio);
        }
        if decimales > MAXIMO_DECIMALES {
            return Err(ErrorMoneda::DemasiadosDecimales {
                maximo: MAXIMO_DECIMALES,
            });
        }

        Ok(Moneda {
            codigo,
            nombre: nombre.to_string(),
            simbolo: simbolo.to_string(),
            decimales,
        })
    }

    /// Reconstruye desde su evento. No revalida: el evento ya ocurrio.
    pub fn desde_evento(evento: &MonedaCreada) -> Moneda {
        Moneda {
            codigo: evento.codigo.clone(),
            nombre: evento.nombre.clone(),
            simbolo: evento.simbolo.clone(),
            decimales: evento.decimales,
        }
    }

    pub fn evento_creacion(&self) -> MonedaCreada {
        MonedaCreada {
            codigo: self.codigo.clone(),
            nombre: self.nombre.clone(),
            simbolo: self.simbolo.clone(),
            decimales: self.decimales,
        }
    }

    pub fn codigo(&self) -> &str {
        &self.codigo
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    pub fn simbolo(&self) -> &str {
        &self.simbolo
    }

    pub fn decimales(&self) -> u32 {
        self.decimales
    }
}

/// Evento de una moneda propia. Las de fabrica no tienen evento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonedaCreada {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
}

impl MonedaCreada {
    pub const TIPO: &str = "MonedaCreada";
}

/// Monedas que trae la aplicación de fábrica (RF-CAM-01), todas con 2 decimales.
pub fn catalogo_de_fabrica() -> Vec<Moneda> {
    [
        ("VES", "Bolívar", "Bs."),
        ("USD", "Dólar estadounidense", "$"),
        ("EUR", "Euro", "€"),
        ("USDT", "Tether", "USDT"),
    ]
    .into_iter()
    .map(|(codigo, nombre, simbolo)| Moneda {
        codigo: codigo.to_string(),
        nombre: nombre.to_string(),
        simbolo: simbolo.to_string(),
        decimales: 2,
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_catalogo_trae_ves_usd_eur_y_usdt_con_2_decimales() {
        let catalogo = catalogo_de_fabrica();

        let codigos: Vec<&str> = catalogo.iter().map(Moneda::codigo).collect();
        assert_eq!(codigos, ["VES", "USD", "EUR", "USDT"]);
        assert!(catalogo.iter().all(|moneda| moneda.decimales() == 2));
    }

    #[test]
    fn el_catalogo_trae_nombre_y_simbolo_de_cada_moneda() {
        let catalogo = catalogo_de_fabrica();

        let ves = &catalogo[0];
        assert_eq!((ves.nombre(), ves.simbolo()), ("Bolívar", "Bs."));
        assert!(
            catalogo
                .iter()
                .all(|m| !m.nombre().is_empty() && !m.simbolo().is_empty())
        );
    }

    #[test]
    fn las_de_fabrica_cumplen_las_mismas_reglas() {
        for moneda in catalogo_de_fabrica() {
            let creada = Moneda::nueva(
                moneda.codigo(),
                moneda.nombre(),
                moneda.simbolo(),
                moneda.decimales(),
            );

            assert_eq!(creada, Ok(moneda));
        }
    }

    #[test]
    fn crea_una_moneda_propia_y_normaliza_el_codigo() {
        let moneda = Moneda::nueva(" cop ", " Peso colombiano ", " $ ", 2).unwrap();

        assert_eq!(moneda.codigo(), "COP");
        assert_eq!(moneda.nombre(), "Peso colombiano");
        assert_eq!(moneda.simbolo(), "$");
        assert_eq!(moneda.decimales(), 2);
    }

    #[test]
    fn acepta_codigos_de_3_a_5_letras() {
        for codigo in ["COP", "ABCD", "ABCDE"] {
            assert!(Moneda::nueva(codigo, "Moneda", "$", 2).is_ok(), "{codigo}");
        }
    }

    #[test]
    fn rechaza_codigos_que_no_son_de_3_a_5_letras() {
        for codigo in ["", "AB", "ABCDEF", "US1", "U D", "ÑAN", "U$D"] {
            let error = Moneda::nueva(codigo, "Moneda", "$", 2).unwrap_err();

            assert_eq!(
                error,
                ErrorMoneda::CodigoInvalido {
                    codigo: codigo.trim().to_uppercase()
                },
                "{codigo:?}"
            );
            assert_eq!(error.campo(), "codigo");
        }
    }

    #[test]
    fn rechaza_nombre_o_simbolo_vacios() {
        let sin_nombre = Moneda::nueva("COP", "  ", "$", 2).unwrap_err();
        let sin_simbolo = Moneda::nueva("COP", "Peso colombiano", "", 2).unwrap_err();

        assert_eq!(sin_nombre, ErrorMoneda::NombreVacio);
        assert_eq!(sin_nombre.campo(), "nombre");
        assert_eq!(sin_simbolo, ErrorMoneda::SimboloVacio);
        assert_eq!(sin_simbolo.campo(), "simbolo");
    }

    #[test]
    fn acepta_de_0_a_8_decimales() {
        assert!(Moneda::nueva("JPY", "Yen", "¥", 0).is_ok());
        assert!(Moneda::nueva("BTC", "Bitcoin", "₿", 8).is_ok());

        let error = Moneda::nueva("XYZ", "Demasiados", "?", 9).unwrap_err();
        assert_eq!(error, ErrorMoneda::DemasiadosDecimales { maximo: 8 });
        assert_eq!(error.campo(), "decimales");
    }

    #[test]
    fn el_error_de_codigo_repetido_es_del_campo_codigo() {
        let error = ErrorMoneda::CodigoRepetido {
            codigo: "USD".to_string(),
        };

        assert_eq!(error.campo(), "codigo");
        assert_eq!(
            error.to_string(),
            "Ya existe una moneda con el código «USD»."
        );
    }

    #[test]
    fn el_evento_reconstruye_la_misma_moneda() {
        let moneda = Moneda::nueva("COP", "Peso colombiano", "$", 2).unwrap();

        assert_eq!(Moneda::desde_evento(&moneda.evento_creacion()), moneda);
    }

    #[test]
    fn el_evento_se_guarda_con_esta_forma_en_json() {
        let evento = Moneda::nueva("COP", "Peso colombiano", "$", 0)
            .unwrap()
            .evento_creacion();

        assert_eq!(
            serde_json::to_value(&evento).unwrap(),
            serde_json::json!({
                "codigo": "COP",
                "nombre": "Peso colombiano",
                "simbolo": "$",
                "decimales": 0
            })
        );
    }
}
