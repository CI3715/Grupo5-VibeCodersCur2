// INV-08: los balances del grupo suman exactamente cero despues de cada gasto.

use division::{GastoDividido, Participante, Regla, TipoRegla, calcular_balances, dividir};
use proptest::prelude::*;
use proptest::sample::Index;
use rust_decimal::Decimal;

fn miembros() -> impl Strategy<Value = Vec<String>> {
    prop::collection::btree_set("[a-z][a-z0-9._]{2,9}", 1..=6)
        .prop_map(|miembros| miembros.into_iter().collect::<Vec<_>>())
}

/// Reparte `total` en partes > 0 proporcionales a `pesos`; lo que sobra va al primero.
fn repartir(total: i128, pesos: &[i128]) -> Vec<i128> {
    let suma: i128 = pesos.iter().sum();
    let mut partes: Vec<i128> = pesos.iter().map(|peso| total * peso / suma).collect();
    partes[0] += total - partes.iter().sum::<i128>();
    partes
}

/// Un gasto de cualquier regla, pagado y dividido entre miembros.
fn gasto(miembros: Vec<String>) -> impl Strategy<Value = GastoDividido> {
    let cantidad = miembros.len();
    (
        any::<Index>(),
        prop::sample::subsequence(miembros.clone(), 1..=cantidad),
        1..=100_000_000_000_i128,
        0..3_usize,
        prop::collection::vec(1..=100_i128, cantidad),
    )
        .prop_map(move |(pagador, participantes, centimos, tipo, pesos)| {
            let pesos = &pesos[..participantes.len()];
            let (tipo, valores) = match tipo {
                0 => (TipoRegla::Iguales, vec![None; participantes.len()]),
                1 => (TipoRegla::Porcentajes, porcentajes_o_montos(10_000, pesos)),
                _ => (TipoRegla::Montos, porcentajes_o_montos(centimos, pesos)),
            };
            let regla = Regla {
                tipo,
                participantes: participantes
                    .into_iter()
                    .zip(valores)
                    .map(|(usuario, valor)| Participante { usuario, valor })
                    .collect(),
            };
            let monto = Decimal::from_i128_with_scale(centimos, 2);
            GastoDividido {
                pagador: pagador.get(&miembros).clone(),
                monto,
                partes: dividir(monto, &regla).unwrap(),
            }
        })
}

/// Valores con dos decimales que suman `total` centesimas.
fn porcentajes_o_montos(total: i128, pesos: &[i128]) -> Vec<Option<Decimal>> {
    repartir(total, pesos)
        .into_iter()
        .map(|valor| Some(Decimal::from_i128_with_scale(valor, 2)))
        .collect()
}

fn grupo() -> impl Strategy<Value = (Vec<String>, Vec<GastoDividido>)> {
    miembros().prop_flat_map(|miembros| {
        let gastos = prop::collection::vec(gasto(miembros.clone()), 0..=12);
        (Just(miembros), gastos)
    })
}

proptest! {
    #[test]
    fn suman_cero_despues_de_cada_gasto((miembros, gastos) in grupo()) {
        for hasta in 0..=gastos.len() {
            let balances = calcular_balances(&miembros, &gastos[..hasta]);

            let suma: Decimal = balances.iter().map(|balance| balance.balance).sum();
            prop_assert!(suma.is_zero(), "suma {}", suma);

            let nombres: Vec<&String> = balances.iter().map(|balance| &balance.usuario).collect();
            prop_assert_eq!(nombres, miembros.iter().collect::<Vec<_>>());
            prop_assert!(balances.iter().all(|balance| balance.balance.scale() == 2));
        }
    }

    #[test]
    fn el_orden_de_los_gastos_no_cambia_los_balances((miembros, gastos) in grupo()) {
        let mut al_reves = gastos.clone();
        al_reves.reverse();

        prop_assert_eq!(
            calcular_balances(&miembros, &gastos),
            calcular_balances(&miembros, &al_reves)
        );
    }
}
