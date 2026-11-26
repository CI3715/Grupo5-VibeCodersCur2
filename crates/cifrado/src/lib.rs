//! Cifrado con frase de paso de la exportacion y los lotes (RF-INT-06).
//! Archivo: cabecera JSON en claro, salto de linea y contenido cifrado en base64.
//!
//! ```
//! use cifrado::{ParametrosKdf, cifrar, descifrar};
//!
//! let params = ParametrosKdf::nuevos(8, 1, 1).unwrap(); // baratos, solo para el ejemplo
//! let archivo = cifrar(b"libro", "una frase larga", &params).unwrap();
//!
//! assert_eq!(descifrar(&archivo, "una frase larga").unwrap(), b"libro");
//! assert!(descifrar(&archivo, "otra frase larga").is_err());
//! ```

mod cabecera;
mod error;
mod parametros;

pub use error::ErrorCifrado;
pub use parametros::ParametrosKdf;

use argon2::{Algorithm, Argon2, Params as ParamsArgon2, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use chacha20poly1305::aead::common::Generate;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

use cabecera::{ALGORITMO, Cabecera, FORMATO, Identificacion, KDF, Params, VERSION};

const LONGITUD_MINIMA_FRASE: usize = 12;
const LONGITUD_SAL: usize = 16;
const LONGITUD_NONCE: usize = 24;
const LONGITUD_CLAVE: usize = 32;

/// Sal y nonce nuevos en cada llamada.
pub fn cifrar(
    contenido: &[u8],
    frase: &str,
    params: &ParametrosKdf,
) -> Result<Vec<u8>, ErrorCifrado> {
    if frase.chars().count() < LONGITUD_MINIMA_FRASE {
        return Err(ErrorCifrado::FraseMuyCorta {
            minimo: LONGITUD_MINIMA_FRASE,
        });
    }

    let sal = <[u8; LONGITUD_SAL]>::generate();
    let nonce = XNonce::generate();
    let cabecera = serde_json::to_string(&Cabecera {
        formato: FORMATO.into(),
        version: VERSION,
        kdf: KDF.into(),
        params: Params {
            memoria_kib: params.memoria_kib,
            iteraciones: params.iteraciones,
            paralelismo: params.paralelismo,
        },
        sal: BASE64.encode(sal),
        algoritmo: ALGORITMO.into(),
        nonce: BASE64.encode(nonce),
    })
    .expect("la cabecera solo tiene textos y numeros");

    // La cabecera va autenticada: alterarla tambien hace fallar el descifrado
    let clave = derivar_clave(frase, &sal, params);
    let cifrado = XChaCha20Poly1305::new((&*clave).into())
        .encrypt(
            &nonce,
            Payload {
                msg: contenido,
                aad: cabecera.as_bytes(),
            },
        )
        .expect("contenido dentro del limite del algoritmo");

    let mut archivo = cabecera.into_bytes();
    archivo.push(b'\n');
    archivo.extend_from_slice(BASE64.encode(cifrado).as_bytes());
    Ok(archivo)
}

/// No distingue frase incorrecta de archivo alterado.
pub fn descifrar(archivo: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
    let (linea_cabecera, cuerpo) = separar(archivo).ok_or(ErrorCifrado::ArchivoInvalido)?;

    let identificacion: Identificacion =
        serde_json::from_slice(linea_cabecera).map_err(|_| ErrorCifrado::ArchivoInvalido)?;
    if identificacion.formato != FORMATO {
        return Err(ErrorCifrado::ArchivoInvalido);
    }
    if identificacion.version != VERSION {
        return Err(ErrorCifrado::VersionNoSoportada {
            encontrada: identificacion.version,
            soportada: VERSION,
        });
    }

    let danado = ErrorCifrado::FraseIncorrectaOArchivoDanado;
    // kdf y algoritmo no se revisan aparte: si cambian, falla la autenticacion
    let cabecera: Cabecera = serde_json::from_slice(linea_cabecera).map_err(|_| danado.clone())?;
    let params = ParametrosKdf::nuevos(
        cabecera.params.memoria_kib,
        cabecera.params.iteraciones,
        cabecera.params.paralelismo,
    )
    .ok_or(danado.clone())?;
    let sal: [u8; LONGITUD_SAL] = decodificar(&cabecera.sal)?;
    let nonce: [u8; LONGITUD_NONCE] = decodificar(&cabecera.nonce)?;
    let cifrado = BASE64.decode(cuerpo).map_err(|_| danado.clone())?;

    let clave = derivar_clave(frase, &sal, &params);
    XChaCha20Poly1305::new((&*clave).into())
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &cifrado,
                aad: linea_cabecera,
            },
        )
        .map_err(|_| danado)
}

fn derivar_clave(
    frase: &str,
    sal: &[u8],
    params: &ParametrosKdf,
) -> Zeroizing<[u8; LONGITUD_CLAVE]> {
    let params = ParamsArgon2::new(
        params.memoria_kib,
        params.iteraciones,
        params.paralelismo,
        Some(LONGITUD_CLAVE),
    )
    .expect("parametros ya validados");
    let mut clave = Zeroizing::new([0u8; LONGITUD_CLAVE]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(frase.as_bytes(), sal, &mut *clave)
        .expect("sal y largo de clave validos");
    clave
}

fn decodificar<const N: usize>(base64: &str) -> Result<[u8; N], ErrorCifrado> {
    BASE64
        .decode(base64)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(ErrorCifrado::FraseIncorrectaOArchivoDanado)
}

/// Acepta `\n` o `\r\n` (Git en Windows puede convertirlos).
fn separar(archivo: &[u8]) -> Option<(&[u8], &[u8])> {
    let fin = archivo.iter().position(|&byte| byte == b'\n')?;
    let cabecera = &archivo[..fin];
    let cabecera = cabecera.strip_suffix(b"\r").unwrap_or(cabecera);
    let cuerpo = &archivo[fin + 1..];
    let cuerpo = cuerpo
        .strip_suffix(b"\r\n")
        .or_else(|| cuerpo.strip_suffix(b"\n"))
        .unwrap_or(cuerpo);
    Some((cabecera, cuerpo))
}
