use serde::{Deserialize, Serialize};

pub(crate) const FORMATO: &str = "cuentas-claras-cifrado";
pub(crate) const VERSION: u32 = 1;
pub(crate) const KDF: &str = "argon2id";
pub(crate) const ALGORITMO: &str = "xchacha20-poly1305";

/// Primera linea del archivo, en claro. No lleva nada del libro.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cabecera {
    pub formato: String,
    pub version: u32,
    pub kdf: String,
    pub params: Params,
    /// Base64.
    pub sal: String,
    pub algoritmo: String,
    /// Base64.
    pub nonce: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Params {
    pub memoria_kib: u32,
    pub iteraciones: u32,
    pub paralelismo: u32,
}

/// Lo minimo para saber si el archivo es nuestro y de que version.
#[derive(Deserialize)]
pub(crate) struct Identificacion {
    pub formato: String,
    pub version: u32,
}
