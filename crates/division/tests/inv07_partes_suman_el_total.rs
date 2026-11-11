// INV-07: las partes suman exactamente el monto y el residuo
// va de a un centimo a los primeros en orden alfabetico.

use division::{Parte, Participante, Regla, TipoRegla, dividir};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use rust_decimal::{Decimal, RoundingStrategy};

const MAXIMO_CENTIMOS: i128 = 99_999_999_999_999_999;

/// Nombres distintos, en desorden.
fn usuarios() -> impl Strategy<Value = Vec<String>> {
    prop::collection::btree_set("[a-z][a-z0-9._]{2,9}", 1..=8)
        .prop_map(|usuarios| usuarios.into_iter().collect::<Vec<_>>())
        .prop_shuffle()
}

/// Montos chicos y grandes, hasta el maximo.
fn total() -> impl Strategy<Value = Decimal> {
    prop_oneof![1..=10_000_i128, 1..=MAXIMO_CENTIMOS]
        .prop_map(|centimos| Decimal::from_i128_with_scale(centimos, 2))
}

/// `cantidad` porcentajes mayores que 0 que suman 100.
fn porcentajes(cantidad: usize) -> impl Strategy<Value = Vec<Decimal>> {
    let posibles: Vec<i64> = (1..10_000).collect();
    prop::sample::subsequence(posibles, cantidad - 1).prop_map(|cortes| {
        let mut bordes = vec![0];
        bordes.extend(cortes);
        bordes.push(10_000);
        bordes
            .windows(2)
            .map(|par| Decimal::new(par[1] - par[0], 2))
            .collect()
    })
}

fn regla(tipo: TipoRegla, usuarios: &[String], valores: Option<&[Decimal]>) -> Regla {
    Regla {
        tipo,
        participantes: usuarios
            .iter()
            .enumerate()
            .map(|(posicion, usuario)| Participante {
                usuario: usuario.clone(),
                valor: valores.map(|valores| valores[posicion]),
            })
            .collect(),
    }
}

fn truncar(valor: Decimal) -> Decimal {
    valor.round_dp_with_strategy(2, RoundingStrategy::ToZero)
}

fn centimo(con_residuo: bool) -> Decimal {
    if con_residuo {
        Decimal::new(1, 2)
    } else {
        Decimal::ZERO
    }
}

/// Lo que cumple toda division.
fn comprobar(partes: &[Parte], usuarios: &[String], total: Decimal) -> Result<(), TestCaseError> {
    let suma: Decimal = partes.iter().map(|parte| parte.monto).sum();
    prop_assert_eq!(suma, total);

    let mut ordenados = usuarios.to_vec();
    ordenados.sort();
    let nombres: Vec<String> = partes.iter().map(|parte| parte.usuario.clone()).collect();
    prop_assert_eq!(nombres, ordenados);

    prop_assert!(partes.iter().all(|parte| parte.monto.scale() == 2));

    // Residuo solo a los primeros, y nunca a todos
    prop_assert!(
        !partes
            .windows(2)
            .any(|par| !par[0].con_residuo && par[1].con_residuo)
    );
    prop_assert!(!partes.last().unwrap().con_residuo);
    Ok(())
}

fn valor_de(usuarios: &[String], valores: &[Decimal], usuario: &str) -> Decimal {
    let posicion = usuarios
        .iter()
        .position(|nombre| nombre == usuario)
        .unwrap();
    valores[posicion]
}

proptest! {
    #[test]
    fn partes_iguales_suman_el_total(usuarios in usuarios(), total in total()) {
        let partes = dividir(total, &regla(TipoRegla::Iguales, &usuarios, None)).unwrap();

        comprobar(&partes, &usuarios, total)?;
        let base = truncar(total / Decimal::from(usuarios.len()));
        for parte in &partes {
            prop_assert_eq!(parte.monto, base + centimo(parte.con_residuo));
        }
    }

    #[test]
    fn porcentajes_suman_el_total(
        (usuarios, porcentajes) in usuarios().prop_flat_map(|usuarios| {
            let cantidad = usuarios.len();
            (Just(usuarios), porcentajes(cantidad))
        }),
        total in total(),
    ) {
        let regla = regla(TipoRegla::Porcentajes, &usuarios, Some(&porcentajes));

        let partes = dividir(total, &regla).unwrap();

        comprobar(&partes, &usuarios, total)?;
        for parte in &partes {
            let porcentaje = valor_de(&usuarios, &porcentajes, &parte.usuario);
            let exacta = total * porcentaje / Decimal::ONE_HUNDRED;
            prop_assert_eq!(parte.monto, truncar(exacta) + centimo(parte.con_residuo));
        }
    }

    #[test]
    fn montos_fijos_quedan_tal_cual(
        (usuarios, centimos) in usuarios().prop_flat_map(|usuarios| {
            let cantidad = usuarios.len();
            (Just(usuarios), prop::collection::vec(1..=100_000_000_000_000_i128, cantidad))
        }),
    ) {
        let montos: Vec<Decimal> = centimos
            .iter()
            .map(|centimos| Decimal::from_i128_with_scale(*centimos, 2))
            .collect();
        let total: Decimal = montos.iter().sum();

        let partes = dividir(total, &regla(TipoRegla::Montos, &usuarios, Some(&montos))).unwrap();

        comprobar(&partes, &usuarios, total)?;
        for parte in &partes {
            prop_assert_eq!(parte.monto, valor_de(&usuarios, &montos, &parte.usuario));
        }
    }

    #[test]
    fn el_orden_de_los_participantes_no_cambia_el_resultado(
        (usuarios, porcentajes) in usuarios().prop_flat_map(|usuarios| {
            let cantidad = usuarios.len();
            (Just(usuarios), porcentajes(cantidad))
        }),
        total in total(),
    ) {
        let por_porcentajes = regla(TipoRegla::Porcentajes, &usuarios, Some(&porcentajes));
        let partes = dividir(total, &por_porcentajes).unwrap();
        let montos: Vec<Decimal> = usuarios
            .iter()
            .map(|usuario| partes.iter().find(|parte| &parte.usuario == usuario).unwrap().monto)
            .collect();

        let reglas = [
            regla(TipoRegla::Iguales, &usuarios, None),
            por_porcentajes,
            regla(TipoRegla::Montos, &usuarios, Some(&montos)),
        ];
        for regla in reglas {
            let mut al_reves = regla.clone();
            al_reves.participantes.reverse();
            prop_assert_eq!(dividir(total, &regla), dividir(total, &al_reves));
        }
    }

    #[test]
    fn rechaza_lo_que_no_suma(
        (usuarios, centesimas) in usuarios().prop_flat_map(|usuarios| {
            let cantidad = usuarios.len();
            (Just(usuarios), prop::collection::vec(1..=10_000_i64, cantidad))
        }),
    ) {
        let valores: Vec<Decimal> = centesimas.iter().map(|valor| Decimal::new(*valor, 2)).collect();
        let suma: Decimal = valores.iter().sum();
        let total = Decimal::ONE_HUNDRED;
        prop_assume!(suma != total);
        let palabra = if suma < total { "faltan" } else { "sobran" };

        let error = dividir(total, &regla(TipoRegla::Porcentajes, &usuarios, Some(&valores))).unwrap_err();
        prop_assert_eq!(error.codigo(), "porcentajes_no_suman");
        prop_assert!(error.mensaje().contains(palabra), "{}", error.mensaje());

        let error = dividir(total, &regla(TipoRegla::Montos, &usuarios, Some(&valores))).unwrap_err();
        prop_assert_eq!(error.codigo(), "montos_no_suman");
        prop_assert!(error.mensaje().contains(palabra), "{}", error.mensaje());
    }
}
