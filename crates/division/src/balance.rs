use std::collections::BTreeMap;

use rust_decimal::Decimal;

use crate::dividir::Parte;

/// Gasto con las partes que devolvio `dividir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoDividido {
    pub pagador: String,
    pub monto: Decimal,
    pub partes: Vec<Parte>,
}

/// Positivo: le deben; negativo: debe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balance {
    pub usuario: String,
    pub balance: Decimal,
}

/// Lo que pago cada uno menos lo que le toca, en orden alfabetico.
/// Incluye a los miembros sin gastos.
pub fn calcular_balances(miembros: &[String], gastos: &[GastoDividido]) -> Vec<Balance> {
    let mut balances: BTreeMap<&str, Decimal> = miembros
        .iter()
        .map(|miembro| (miembro.as_str(), Decimal::ZERO))
        .collect();

    for gasto in gastos {
        *balances.entry(&gasto.pagador).or_default() += gasto.monto;
        for parte in &gasto.partes {
            *balances.entry(&parte.usuario).or_default() -= parte.monto;
        }
    }

    balances
        .into_iter()
        .map(|(usuario, mut balance)| {
            balance.rescale(2);
            Balance {
                usuario: usuario.to_string(),
                balance,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use rust_decimal_macros::dec;

    use super::*;
    use crate::dividir::{Participante, Regla, TipoRegla, dividir};

    fn gasto(
        pagador: &str,
        monto: Decimal,
        tipo: TipoRegla,
        valores: &[(&str, Decimal)],
    ) -> GastoDividido {
        let regla = Regla {
            tipo,
            participantes: valores
                .iter()
                .map(|(usuario, valor)| Participante {
                    usuario: usuario.to_string(),
                    valor: Some(*valor),
                })
                .collect(),
        };
        GastoDividido {
            pagador: pagador.to_string(),
            monto,
            partes: dividir(monto, &regla).unwrap(),
        }
    }

    fn iguales(pagador: &str, monto: Decimal, usuarios: &[&str]) -> GastoDividido {
        let valores: Vec<_> = usuarios.iter().map(|usuario| (*usuario, dec!(0))).collect();
        gasto(pagador, monto, TipoRegla::Iguales, &valores)
    }

    fn miembros(usuarios: &[&str]) -> Vec<String> {
        usuarios.iter().map(|usuario| usuario.to_string()).collect()
    }

    /// "ana +60.00"
    fn resumen(balances: &[Balance]) -> Vec<String> {
        balances
            .iter()
            .map(|balance| {
                let signo = if balance.balance.is_sign_positive() {
                    "+"
                } else {
                    ""
                };
                format!("{} {signo}{}", balance.usuario, balance.balance)
            })
            .collect()
    }

    fn suma(balances: &[Balance]) -> Decimal {
        balances.iter().map(|balance| balance.balance).sum()
    }

    #[test]
    fn el_pagador_queda_a_favor_y_los_demas_deben() {
        let gastos = [iguales("ana", dec!(90), &["carla", "ana", "beto"])];

        let balances = calcular_balances(&miembros(&["carla", "beto", "ana"]), &gastos);

        assert_eq!(
            resumen(&balances),
            ["ana +60.00", "beto -30.00", "carla -30.00"]
        );
        assert_eq!(suma(&balances), dec!(0));
    }

    #[test]
    fn el_residuo_cuenta_en_el_balance() {
        let gastos = [iguales("beto", dec!(100), &["ana", "beto", "carla"])];

        let balances = calcular_balances(&miembros(&["ana", "beto", "carla"]), &gastos);

        assert_eq!(
            resumen(&balances),
            ["ana -33.34", "beto +66.67", "carla -33.33"]
        );
        assert_eq!(suma(&balances), dec!(0));
    }

    #[test]
    fn el_pagador_puede_no_participar() {
        let gastos = [gasto(
            "ana",
            dec!(50),
            TipoRegla::Montos,
            &[("beto", dec!(50))],
        )];

        let balances = calcular_balances(&miembros(&["ana", "beto"]), &gastos);

        assert_eq!(resumen(&balances), ["ana +50.00", "beto -50.00"]);
    }

    #[test]
    fn los_miembros_sin_gastos_quedan_en_cero() {
        let todos = miembros(&["ana", "beto", "dani"]);

        let sin_gastos = calcular_balances(&todos, &[]);
        assert_eq!(
            resumen(&sin_gastos),
            ["ana +0.00", "beto +0.00", "dani +0.00"]
        );

        let gastos = [iguales("ana", dec!(10), &["ana", "beto"])];
        let balances = calcular_balances(&todos, &gastos);
        assert_eq!(
            resumen(&balances),
            ["ana +5.00", "beto -5.00", "dani +0.00"]
        );
    }

    #[test]
    fn una_deuda_saldada_queda_en_cero() {
        let gastos = [
            iguales("ana", dec!(50), &["ana", "beto"]),
            iguales("beto", dec!(50), &["ana", "beto"]),
        ];

        let balances = calcular_balances(&miembros(&["ana", "beto"]), &gastos);

        assert_eq!(resumen(&balances), ["ana +0.00", "beto +0.00"]);
        assert_eq!(balances[1].balance.to_string(), "0.00");
    }

    #[test]
    fn tambien_cuenta_a_quien_no_esta_en_miembros() {
        // Asi la suma sigue en cero
        let gastos = [iguales("ana", dec!(30), &["ana", "beto", "carla"])];

        let balances = calcular_balances(&miembros(&["ana"]), &gastos);

        assert_eq!(
            resumen(&balances),
            ["ana +20.00", "beto -10.00", "carla -10.00"]
        );
        assert_eq!(suma(&balances), dec!(0));
    }
}
