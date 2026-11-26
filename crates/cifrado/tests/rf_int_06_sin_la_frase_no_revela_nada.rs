mod comun;

use std::collections::BTreeSet;

use cifrado::{ErrorCifrado, cifrar, descifrar};
use comun::{FRASE, LIBRO, baratos, cabecera};

fn claves(valor: &serde_json::Value) -> BTreeSet<&str> {
    valor
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[test]
fn una_frase_incorrecta_da_un_error_claro() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();

    let error = descifrar(&archivo, "caballo bateria grapa.").unwrap_err();

    assert_eq!(error, ErrorCifrado::FraseIncorrectaOArchivoDanado);
    assert_eq!(
        error.to_string(),
        "Frase de paso incorrecta o archivo dañado."
    );
}

#[test]
fn alterar_cualquier_byte_del_archivo_da_error() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let inicio_cuerpo = archivo.iter().position(|&b| b == b'\n').unwrap() + 1;

    for i in 0..archivo.len() {
        let mut alterado = archivo.clone();
        alterado[i] ^= 0x01;

        let resultado = descifrar(&alterado, FRASE);

        assert!(resultado.is_err(), "byte {i} alterado y se descifro");
        if i >= inicio_cuerpo {
            assert_eq!(
                resultado.unwrap_err(),
                ErrorCifrado::FraseIncorrectaOArchivoDanado,
                "byte {i}"
            );
        }
    }
}

#[test]
fn la_cabecera_va_autenticada_aunque_el_cambio_no_altere_su_significado() {
    let mut archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    archivo.insert(1, b' ');

    assert_eq!(
        descifrar(&archivo, FRASE).unwrap_err(),
        ErrorCifrado::FraseIncorrectaOArchivoDanado
    );
}

#[test]
fn la_cabecera_en_claro_no_tiene_datos_del_libro() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let cabecera = cabecera(&archivo);

    assert_eq!(
        claves(&cabecera),
        BTreeSet::from([
            "formato",
            "version",
            "kdf",
            "params",
            "sal",
            "algoritmo",
            "nonce"
        ])
    );
    assert_eq!(
        claves(&cabecera["params"]),
        BTreeSet::from(["memoria_kib", "iteraciones", "paralelismo"])
    );
    assert_eq!(cabecera["formato"], "cuentas-claras-cifrado");
    assert_eq!(cabecera["kdf"], "argon2id");
    assert_eq!(cabecera["algoritmo"], "xchacha20-poly1305");
}

#[test]
fn ningun_dato_del_libro_aparece_en_el_archivo() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let texto = String::from_utf8(archivo).unwrap();

    for dato in [
        "cuentas-claras-libro",
        "exportado_en",
        "eventos",
        "2026-11",
        "CuentaCreada",
        "laptop",
        "Efectivo",
        "151.67",
        "Almuerzo",
        FRASE,
    ] {
        assert!(!texto.contains(dato), "aparece {dato:?}");
    }
}
