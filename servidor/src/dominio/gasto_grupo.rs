use division::{Parte, TipoRegla};

use rust_decimal::Decimal;
use thiserror::Error;

/// Parte definitiva de un gasto compartido.
///
/// Estas partes son las calculadas por el servidor
/// utilizando el crate `division`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParteGasto {
    pub usuario: String,
    pub monto: Decimal,
    pub con_residuo: bool,
}

impl From<Parte> for ParteGasto {
    fn from(parte: Parte) -> Self {
        Self {
            usuario: parte.usuario,
            monto: parte.monto,
            con_residuo: parte.con_residuo,
        }
    }
}

/// Gasto compartido ya validado y dividido.
///
/// El monto y las partes utilizan Decimal exacto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoGrupo {
    id: String,
    grupo_id: String,
    concepto: String,
    monto: Decimal,
    fecha: String,
    pagador: String,
    tipo_regla: TipoRegla,
    partes: Vec<ParteGasto>,
}

/// Errores propios del gasto una vez calculada
/// la división.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorGastoGrupo {
    #[error("El concepto del gasto es obligatorio.")]
    ConceptoVacio,

    #[error("La fecha del gasto es obligatoria.")]
    FechaVacia,

    #[error("El gasto debe tener al menos una parte calculada.")]
    SinPartes,
}

impl ErrorGastoGrupo {
    pub fn campo(&self) -> &'static str {
        match self {
            Self::ConceptoVacio => "concepto",

            Self::FechaVacia => "fecha",

            Self::SinPartes => "regla",
        }
    }
}

impl GastoGrupo {
    /// Construye el gasto usando las partes que ya calculó
    /// `division::dividir`.
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        id: String,
        grupo_id: String,
        concepto: String,
        monto: Decimal,
        fecha: String,
        pagador: String,
        tipo_regla: TipoRegla,
        partes: Vec<Parte>,
    ) -> Result<Self, ErrorGastoGrupo> {
        let concepto = concepto.trim();

        if concepto.is_empty() {
            return Err(ErrorGastoGrupo::ConceptoVacio);
        }

        let fecha = fecha.trim();

        if fecha.is_empty() {
            return Err(ErrorGastoGrupo::FechaVacia);
        }

        if partes.is_empty() {
            return Err(ErrorGastoGrupo::SinPartes);
        }

        Ok(Self {
            id,
            grupo_id,
            concepto: concepto.to_string(),
            monto,
            fecha: fecha.to_string(),
            pagador,
            tipo_regla,

            partes: partes.into_iter().map(ParteGasto::from).collect(),
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn grupo_id(&self) -> &str {
        &self.grupo_id
    }

    pub fn concepto(&self) -> &str {
        &self.concepto
    }

    pub fn monto(&self) -> Decimal {
        self.monto
    }

    pub fn fecha(&self) -> &str {
        &self.fecha
    }

    pub fn pagador(&self) -> &str {
        &self.pagador
    }

    pub fn tipo_regla(&self) -> TipoRegla {
        self.tipo_regla
    }

    pub fn partes(&self) -> &[ParteGasto] {
        &self.partes
    }
}

#[cfg(test)]
mod tests {
    use division::{Participante, Regla, TipoRegla, dividir};

    use rust_decimal::Decimal;

    use super::*;

    #[test]
    fn conserva_las_partes_y_el_residuo_calculados_por_division() {
        let regla = Regla {
            tipo: TipoRegla::Iguales,

            participantes: ["ana", "beto", "carla"]
                .into_iter()
                .map(|usuario| Participante {
                    usuario: usuario.to_string(),
                    valor: None,
                })
                .collect(),
        };

        let monto = Decimal::new(10_000, 2);

        let partes = dividir(monto, &regla).unwrap();

        let gasto = GastoGrupo::nuevo(
            "gasto-1".to_string(),
            "grupo-1".to_string(),
            "Cena".to_string(),
            monto,
            "2026-11-11".to_string(),
            "ana".to_string(),
            TipoRegla::Iguales,
            partes,
        )
        .unwrap();

        assert_eq!(gasto.partes()[0].usuario, "ana");

        assert_eq!(gasto.partes()[0].monto.to_string(), "33.34");

        assert!(gasto.partes()[0].con_residuo);
    }

    #[test]
    fn rechaza_concepto_vacio() {
        let error = GastoGrupo::nuevo(
            "gasto-1".to_string(),
            "grupo-1".to_string(),
            "   ".to_string(),
            Decimal::new(1000, 2),
            "2026-11-11".to_string(),
            "ana".to_string(),
            TipoRegla::Iguales,
            vec![Parte {
                usuario: "ana".to_string(),

                monto: Decimal::new(1000, 2),

                con_residuo: false,
            }],
        )
        .unwrap_err();

        assert_eq!(error, ErrorGastoGrupo::ConceptoVacio);
    }
}
