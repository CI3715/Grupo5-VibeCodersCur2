use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{
    Error as ErrorPasswordHash, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};

use crate::aplicacion::puertos::{ErrorHasher, HasherContrasenas};

/// Argon2id con sal aleatoria por hash (formato PHC).
pub struct HasherArgon2 {
    argon2: Argon2<'static>,
}

impl HasherArgon2 {
    /// Parametros por defecto (los de OWASP).
    pub fn nuevo() -> Self {
        Self {
            argon2: Argon2::default(),
        }
    }
}

impl Default for HasherArgon2 {
    fn default() -> Self {
        Self::nuevo()
    }
}

impl HasherContrasenas for HasherArgon2 {
    fn hashear(&self, contrasena: &str) -> Result<String, ErrorHasher> {
        let sal = SaltString::generate(&mut OsRng);

        self.argon2
            .hash_password(contrasena.as_bytes(), &sal)
            .map(|hash| hash.to_string())
            .map_err(|_| ErrorHasher::Interno)
    }

    /// Hash ilegible = dato corrupto, por eso `Err`.
    fn verificar(&self, contrasena: &str, hash: &str) -> Result<bool, ErrorHasher> {
        let hash = PasswordHash::new(hash).map_err(|_| ErrorHasher::Interno)?;

        match self.argon2.verify_password(contrasena.as_bytes(), &hash) {
            Ok(()) => Ok(true),
            Err(ErrorPasswordHash::Password) => Ok(false),
            Err(_) => Err(ErrorHasher::Interno),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTRASENA: &str = "supersecreta123";

    #[test]
    fn verifica_la_contrasena_correcta_y_rechaza_otra() {
        let hasher = HasherArgon2::nuevo();

        let hash = hasher.hashear(CONTRASENA).unwrap();

        assert_eq!(hasher.verificar(CONTRASENA, &hash), Ok(true));
        assert_eq!(hasher.verificar("supersecreta124", &hash), Ok(false));
        assert_eq!(hasher.verificar("", &hash), Ok(false));
    }

    #[test]
    fn el_hash_no_permite_recuperar_la_contrasena() {
        let hasher = HasherArgon2::nuevo();

        let hash = hasher.hashear(CONTRASENA).unwrap();
        let partes = PasswordHash::new(&hash).unwrap();

        // Ni en claro ni en base64
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains(CONTRASENA));
        assert!(!hash.contains("c3VwZXJzZWNyZXRhMTIz"));
        // Largo fijo
        let otro = hasher.hashear(&"x".repeat(200)).unwrap();
        assert_eq!(hash.len(), otro.len());
        assert_eq!(partes.hash.unwrap().len(), 32);
    }

    #[test]
    fn dos_hashes_de_la_misma_contrasena_son_distintos() {
        let hasher = HasherArgon2::nuevo();

        let primero = hasher.hashear(CONTRASENA).unwrap();
        let segundo = hasher.hashear(CONTRASENA).unwrap();

        assert_ne!(primero, segundo);
        // Cada uno con su sal
        let sal_primero = PasswordHash::new(&primero).unwrap().salt.unwrap();
        let sal_segundo = PasswordHash::new(&segundo).unwrap().salt.unwrap();
        assert_ne!(sal_primero, sal_segundo);
        // Ambos verifican
        assert_eq!(hasher.verificar(CONTRASENA, &primero), Ok(true));
        assert_eq!(hasher.verificar(CONTRASENA, &segundo), Ok(true));
    }

    #[test]
    fn un_hash_guardado_ilegible_es_error_interno() {
        let hasher = HasherArgon2::nuevo();

        for hash in ["", "no-es-un-hash", "hash-prueba-1234"] {
            assert_eq!(
                hasher.verificar(CONTRASENA, hash),
                Err(ErrorHasher::Interno),
                "{hash:?}"
            );
        }
    }

    #[test]
    fn verifica_un_hash_hecho_por_otra_instancia() {
        // Sirve tras reiniciar el servidor
        let hash = HasherArgon2::nuevo().hashear(CONTRASENA).unwrap();

        assert_eq!(HasherArgon2::nuevo().verificar(CONTRASENA, &hash), Ok(true));
    }
}
