mod comun;

use cifrado::{ErrorCifrado, cifrar, descifrar};
use comun::{FRASE, LIBRO, baratos, cabecera};

/// Reescribe la cabecera del archivo con un cambio.
fn con_cabecera(archivo: &[u8], cambio: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let mut nueva = cabecera(archivo);
    cambio(&mut nueva);
    let cuerpo = &archivo[archivo.iter().position(|&b| b == b'\n').unwrap()..];
    [serde_json::to_vec(&nueva).unwrap(), cuerpo.to_vec()].concat()
}

#[test]
fn rechaza_frases_de_menos_de_12_caracteres() {
    let error = cifrar(LIBRO.as_bytes(), "ñandú ñoño!", &baratos()).unwrap_err();

    assert_eq!(error, ErrorCifrado::FraseMuyCorta { minimo: 12 });
    assert!(cifrar(LIBRO.as_bytes(), "ñandú ñoño!!", &baratos()).is_ok());
}

#[test]
fn una_version_no_soportada_dice_cual_tiene_y_cual_soporta() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let futuro = con_cabecera(&archivo, |c| c["version"] = 2.into());

    let error = descifrar(&futuro, FRASE).unwrap_err();

    assert_eq!(
        error,
        ErrorCifrado::VersionNoSoportada {
            encontrada: 2,
            soportada: 1
        }
    );
    assert!(error.to_string().contains("versión 2"));
    assert!(error.to_string().contains("versión 1"));
}

#[test]
fn una_exportacion_sin_cifrar_u_otro_archivo_no_se_confunde() {
    for archivo in [LIBRO.as_bytes(), b"", b"hola\nmundo", b"\x00\xff\n\x01"] {
        assert_eq!(
            descifrar(archivo, FRASE).unwrap_err(),
            ErrorCifrado::ArchivoInvalido
        );
    }
}

#[test]
fn parametros_invalidos_en_la_cabecera_dan_error_sin_derivar() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let manipulado = con_cabecera(&archivo, |c| {
        c["params"]["memoria_kib"] = 1.into();
        c["params"]["paralelismo"] = 0.into();
    });

    assert_eq!(
        descifrar(&manipulado, FRASE).unwrap_err(),
        ErrorCifrado::FraseIncorrectaOArchivoDanado
    );
}
