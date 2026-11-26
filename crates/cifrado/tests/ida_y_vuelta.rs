mod comun;

use cifrado::{cifrar, descifrar};
use comun::{FRASE, LIBRO, baratos, cabecera};

#[test]
fn con_la_frase_correcta_recupera_el_contenido_exacto() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();

    assert_eq!(descifrar(&archivo, FRASE).unwrap(), LIBRO.as_bytes());
}

#[test]
fn un_libro_vacio_tambien_va_y_vuelve() {
    let archivo = cifrar(b"", FRASE, &baratos()).unwrap();

    assert_eq!(descifrar(&archivo, FRASE).unwrap(), b"");
}

#[test]
fn dos_cifrados_del_mismo_contenido_son_distintos() {
    let a = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let b = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();

    assert_ne!(a, b);
    assert_ne!(cabecera(&a)["sal"], cabecera(&b)["sal"]);
    assert_ne!(cabecera(&a)["nonce"], cabecera(&b)["nonce"]);
    assert_eq!(descifrar(&a, FRASE).unwrap(), descifrar(&b, FRASE).unwrap());
}

#[test]
fn tolera_fin_de_linea_de_windows() {
    let archivo = cifrar(LIBRO.as_bytes(), FRASE, &baratos()).unwrap();
    let mut con_crlf = String::from_utf8(archivo).unwrap().replace('\n', "\r\n");
    con_crlf.push_str("\r\n");

    assert_eq!(
        descifrar(con_crlf.as_bytes(), FRASE).unwrap(),
        LIBRO.as_bytes()
    );
}
