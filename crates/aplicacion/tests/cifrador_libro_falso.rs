use aplicacion::fakes::CifradorLibroFalso;
use aplicacion::puertos::{CifradorLibro, ErrorCifradoLibro};

#[test]
fn cifra_y_descifra_el_contenido_completo() {
    let cifrador = CifradorLibroFalso::nuevo("frase-secreta-de-prueba");

    let original = b"eventos del libro";

    let cifrado = cifrador
        .cifrar(original, "frase-secreta-de-prueba")
        .expect("debe poder cifrar");

    assert_ne!(cifrado, original);

    let recuperado = cifrador
        .descifrar(&cifrado, "frase-secreta-de-prueba")
        .expect("debe poder descifrar");

    assert_eq!(recuperado, original);
}

#[test]
fn frase_incorrecta_no_devuelve_contenido() {
    let cifrador = CifradorLibroFalso::nuevo("frase-correcta");

    let cifrado = cifrador.cifrar(b"contenido", "frase-correcta").unwrap();

    assert_eq!(
        cifrador.descifrar(&cifrado, "frase-incorrecta",),
        Err(ErrorCifradoLibro::FraseIncorrectaOContenidoDanado)
    );
}

#[test]
fn contenido_alterado_se_rechaza() {
    let cifrador = CifradorLibroFalso::nuevo("frase-correcta");

    assert_eq!(
        cifrador.descifrar(b"esto-no-es-un-lote-cifrado", "frase-correcta",),
        Err(ErrorCifradoLibro::ArchivoInvalido)
    );
}
