// Ejemplos de la especificacion: division, balance y flujo completo

use division::{
    Balance, GastoDividido, Parte, Participante, Regla, TipoRegla, calcular_balances, dividir,
};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn iguales(usuarios: &[&str]) -> Regla {
    Regla {
        tipo: TipoRegla::Iguales,
        participantes: usuarios
            .iter()
            .map(|usuario| Participante {
                usuario: usuario.to_string(),
                valor: None,
            })
            .collect(),
    }
}

fn con_valores(tipo: TipoRegla, valores: &[(&str, Decimal)]) -> Regla {
    Regla {
        tipo,
        participantes: valores
            .iter()
            .map(|(usuario, valor)| Participante {
                usuario: usuario.to_string(),
                valor: Some(*valor),
            })
            .collect(),
    }
}

/// "ana 33.34*": el * marca el residuo
fn resumen(partes: &[Parte]) -> Vec<String> {
    partes
        .iter()
        .map(|parte| {
            let marca = if parte.con_residuo { "*" } else { "" };
            format!("{} {}{marca}", parte.usuario, parte.monto)
        })
        .collect()
}

fn resumen_balances(balances: &[Balance]) -> Vec<String> {
    balances
        .iter()
        .map(|balance| format!("{} {}", balance.usuario, balance.balance))
        .collect()
}

#[test]
fn cien_en_partes_iguales() {
    let partes = dividir(dec!(100.00), &iguales(&["ana", "beto", "carla"])).unwrap();

    assert_eq!(
        resumen(&partes),
        ["ana 33.34*", "beto 33.33", "carla 33.33"]
    );
}

#[test]
fn diez_por_porcentajes() {
    let regla = con_valores(
        TipoRegla::Porcentajes,
        &[
            ("ana", dec!(33.33)),
            ("beto", dec!(33.33)),
            ("carla", dec!(33.34)),
        ],
    );

    let partes = dividir(dec!(10.00), &regla).unwrap();

    assert_eq!(resumen(&partes), ["ana 3.34*", "beto 3.33", "carla 3.33"]);
}

#[test]
fn ciento_veinte_por_montos_fijos_sin_redondeo() {
    let regla = con_valores(
        TipoRegla::Montos,
        &[
            ("ana", dec!(50.00)),
            ("beto", dec!(40.00)),
            ("carla", dec!(30.00)),
        ],
    );

    let partes = dividir(dec!(120.00), &regla).unwrap();

    assert_eq!(resumen(&partes), ["ana 50.00", "beto 40.00", "carla 30.00"]);
}

#[test]
fn rechazos_con_la_diferencia() {
    let porcentajes = con_valores(
        TipoRegla::Porcentajes,
        &[("ana", dec!(50)), ("beto", dec!(25)), ("carla", dec!(20))],
    );
    let error = dividir(dec!(60.00), &porcentajes).unwrap_err();
    assert_eq!(error.mensaje(), "Los porcentajes suman 95; faltan 5");

    let montos = con_valores(
        TipoRegla::Montos,
        &[
            ("ana", dec!(50.00)),
            ("beto", dec!(40.00)),
            ("carla", dec!(28.00)),
        ],
    );
    let error = dividir(dec!(120.00), &montos).unwrap_err();
    assert_eq!(error.mensaje(), "Los montos suman 118,00; faltan 2,00");
}

#[test]
fn balance_del_grupo() {
    let miembros = ["ana", "beto", "carla"].map(String::from);
    let tres = ["ana", "beto", "carla"];

    // ana paga 100,00 en partes iguales
    let primero = GastoDividido {
        pagador: "ana".into(),
        monto: dec!(100.00),
        partes: dividir(dec!(100.00), &iguales(&tres)).unwrap(),
    };
    let balances = calcular_balances(&miembros, std::slice::from_ref(&primero));
    assert_eq!(
        resumen_balances(&balances),
        ["ana 66.66", "beto -33.33", "carla -33.33"]
    );

    // beto intenta 95% y luego corrige a 50/25/25
    let mal = con_valores(
        TipoRegla::Porcentajes,
        &[("ana", dec!(50)), ("beto", dec!(25)), ("carla", dec!(20))],
    );
    assert!(dividir(dec!(60.00), &mal).is_err());
    let bien = con_valores(
        TipoRegla::Porcentajes,
        &[("ana", dec!(50)), ("beto", dec!(25)), ("carla", dec!(25))],
    );
    let segundo = GastoDividido {
        pagador: "beto".into(),
        monto: dec!(60.00),
        partes: dividir(dec!(60.00), &bien).unwrap(),
    };
    assert_eq!(
        resumen(&segundo.partes),
        ["ana 30.00", "beto 15.00", "carla 15.00"]
    );

    let balances = calcular_balances(&miembros, &[primero, segundo]);

    assert_eq!(
        resumen_balances(&balances),
        ["ana 36.66", "beto 11.67", "carla -48.33"]
    );
    let suma: Decimal = balances.iter().map(|balance| balance.balance).sum();
    assert_eq!(suma.to_string(), "0.00");
}
