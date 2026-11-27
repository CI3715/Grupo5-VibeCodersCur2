//! Adaptador de Git para sincronizar el libro entre dispositivos propios
//! (Entrega 8, RF-INT-03).
//!
//! El destino es un repositorio Git remoto del usuario. La app mantiene una
//! copia local en su carpeta de datos y organiza los lotes así:
//!
//! ```text
//! dispositivos/
//!   <dispositivo>/
//!     <lote>.lote      contenido ya cifrado, nunca se modifica
//! ```
//!
//! Cada dispositivo escribe solo en su carpeta y nunca reescribe un lote,
//! así que dos dispositivos nunca tocan el mismo archivo y la fusión de Git
//! no puede tener conflictos.
//!
//! Las credenciales llegan desde el almacén de secretos del sistema y solo
//! se entregan a libgit2 cuando el remoto las pide: no se escriben en la
//! configuración del repositorio, en la URL ni en ningún archivo.
//!
//! Implementa el puerto `TransporteSincronizacion` de la capa de aplicación.
//! Git transporta lotes cifrados como bytes opacos y no interpreta su contenido.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use aplicacion::puertos::{
    ErrorTransporteSincronizacion, LoteSincronizacion, TransporteSincronizacion,
};
use git2::build::{CheckoutBuilder, RepoBuilder};
use git2::{
    Cred, CredentialType, ErrorClass, ErrorCode, FetchOptions, Oid, PushOptions, RemoteCallbacks,
    Repository, Signature,
};
use thiserror::Error;

/// Carpeta del repositorio donde vive la carpeta de cada dispositivo.
pub const CARPETA_DISPOSITIVOS: &str = "dispositivos";
/// Extensión de los archivos de lote.
pub const EXTENSION_LOTE: &str = "lote";
/// Rama que se usa cuando el remoto está vacío.
const RAMA_POR_DEFECTO: &str = "main";
const REMOTO: &str = "origin";
/// Veces que `publicar` vuelve a traer e integrar el remoto si cambió
/// mientras tanto, antes de rendirse con [`ErrorTransporteGit::RemotoCambio`].
const INTENTOS_PUBLICAR: u32 = 3;

/// Usuario y token para un remoto HTTPS.
#[derive(Clone, PartialEq, Eq)]
pub struct CredencialesGit {
    pub usuario: String,
    pub token: String,
}

impl std::fmt::Debug for CredencialesGit {
    // El token no aparece ni en los registros ni en los mensajes de error.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredencialesGit")
            .field("usuario", &self.usuario)
            .field("token", &"***")
            .finish()
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ErrorTransporteGit {
    /// Sin conexión, URL equivocada o repositorio que no existe.
    #[error("No se pudo llegar al repositorio: {0}")]
    DestinoInaccesible(String),

    /// El remoto pidió credenciales y rechazó las que había, o no había.
    #[error("El repositorio rechazó las credenciales: {0}")]
    CredencialesRechazadas(String),

    /// El remoto siguió cambiando después de varios reintentos.
    #[error("El repositorio cambió mientras se publicaba; se reintentará.")]
    RemotoCambio,

    /// Un lote con ese id ya existe con otro contenido: los lotes no se
    /// reescriben.
    #[error("El lote {0} ya existe con otro contenido.")]
    LoteDistinto(String),

    /// Falla de la copia local (disco, permisos, repositorio dañado).
    #[error("Falló la copia local del repositorio: {0}")]
    Local(String),
}

/// Transporte por un repositorio Git remoto.
pub struct TransporteGit {
    url: String,
    /// Copia local del repositorio, dentro de la carpeta de datos de la app.
    directorio: PathBuf,
    dispositivo: String,
    credenciales: Option<CredencialesGit>,
}

impl TransporteGit {
    /// `url` puede ser `https://...` o una ruta local (las pruebas usan un
    /// repositorio bare en un directorio temporal). `directorio` es donde se
    /// guarda la copia local; se clona la primera vez que se usa.
    pub fn nuevo(
        url: impl Into<String>,
        directorio: impl Into<PathBuf>,
        dispositivo: impl Into<String>,
        credenciales: Option<CredencialesGit>,
    ) -> Result<Self, ErrorTransporteGit> {
        let dispositivo = dispositivo.into();
        if !nombre_valido(&dispositivo) {
            return Err(ErrorTransporteGit::Local(format!(
                "nombre de dispositivo inválido: {dispositivo:?}"
            )));
        }
        Ok(Self {
            url: url.into(),
            directorio: directorio.into(),
            dispositivo,
            credenciales,
        })
    }

    /// Paso 1 de la sincronización: trae el remoto, lo integra en la copia
    /// local y devuelve los lotes de OTROS dispositivos cuyo id no está en
    /// `lotes_ya_leidos`, ordenados por dispositivo y id.
    pub fn traer(
        &mut self,
        lotes_ya_leidos: &[String],
    ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteGit> {
        let repo = self.abrir_o_clonar()?;
        // Lo enviado y no publicado queda confirmado antes de integrar el
        // remoto, para que la integración no lo saque del índice.
        self.confirmar(&repo)?;
        self.traer_e_integrar(&repo)?;
        self.leer_lotes_ajenos(lotes_ya_leidos)
    }

    /// Paso 3: escribe el lote en la carpeta de este dispositivo y lo agrega
    /// al índice. No lo sube: eso lo hace [`Self::publicar`].
    ///
    /// Escribir otra vez el mismo lote con el mismo contenido no hace nada;
    /// con otro contenido falla, porque los lotes no se modifican.
    pub fn enviar(&mut self, lote: &LoteSincronizacion) -> Result<(), ErrorTransporteGit> {
        if lote.dispositivo_origen != self.dispositivo {
            return Err(ErrorTransporteGit::Local(format!(
                "este dispositivo solo escribe en su carpeta ({}), no en la de {}",
                self.dispositivo, lote.dispositivo_origen
            )));
        }
        if !nombre_valido(&lote.id) {
            return Err(ErrorTransporteGit::Local(format!(
                "id de lote inválido: {:?}",
                lote.id
            )));
        }

        let repo = self.abrir_o_clonar()?;
        let relativa = ruta_relativa_lote(&self.dispositivo, &lote.id);
        let absoluta = self.directorio.join(&relativa);

        if absoluta.exists() {
            let actual = fs::read(&absoluta).map_err(local)?;
            if actual == lote.contenido {
                return Ok(());
            }
            return Err(ErrorTransporteGit::LoteDistinto(lote.id.clone()));
        }

        escribir_con_renombre(&absoluta, &lote.contenido)?;

        let mut indice = repo.index().map_err(local)?;
        indice.add_path(&relativa).map_err(local)?;
        indice.write().map_err(local)?;
        Ok(())
    }

    /// Paso 4: confirma lo enviado y lo sube. Si el remoto cambió mientras
    /// tanto, vuelve a traerlo, lo integra y reintenta. Sin nada nuevo que
    /// subir, no hace nada.
    pub fn publicar(&mut self) -> Result<(), ErrorTransporteGit> {
        let repo = self.abrir_o_clonar()?;
        self.confirmar(&repo)?;

        for _ in 0..INTENTOS_PUBLICAR {
            // Traer antes de empujar: si el remoto avanzó, se integra aquí y
            // el push siempre es de avance rápido.
            self.traer_e_integrar(&repo)?;

            let Some(local) = commit_de_head(&repo)? else {
                // Nada confirmado y el remoto vacío: no hay qué publicar.
                return Ok(());
            };
            let rama = rama_actual(&repo)?;
            if self.commit_remoto(&repo, &rama)? == Some(local) {
                return Ok(());
            }

            match self.empujar(&repo, &rama)? {
                Empuje::Aceptado => return Ok(()),
                Empuje::Rechazado => continue,
            }
        }
        Err(ErrorTransporteGit::RemotoCambio)
    }

    // --- Copia local -------------------------------------------------------

    fn abrir_o_clonar(&self) -> Result<Repository, ErrorTransporteGit> {
        if self.directorio.join(".git").exists() {
            let repo = Repository::open(&self.directorio).map_err(local)?;
            // Si el usuario cambió la URL del destino, la copia sigue al
            // remoto nuevo.
            if repo
                .find_remote(REMOTO)
                .ok()
                .and_then(|r| r.url().ok().map(str::to_string))
                .as_deref()
                != Some(self.url.as_str())
            {
                repo.remote_set_url(REMOTO, &self.url).map_err(local)?;
                // Las referencias del remoto anterior ya no dicen nada del
                // nuevo: sin borrarlas, `publicar` creería que no falta nada.
                let viejas: Vec<String> = repo
                    .references_glob(&format!("refs/remotes/{REMOTO}/*"))
                    .map_err(local)?
                    .filter_map(|r| r.ok()?.name().ok().map(str::to_string))
                    .collect();
                for nombre in viejas {
                    repo.find_reference(&nombre)
                        .and_then(|mut r| r.delete())
                        .map_err(local)?;
                }
            }
            return Ok(repo);
        }

        if let Some(padre) = self.directorio.parent() {
            fs::create_dir_all(padre).map_err(local)?;
        }
        let mut constructor = RepoBuilder::new();
        constructor.fetch_options(self.opciones_fetch());
        let resultado = constructor.clone(&self.url, &self.directorio);
        match resultado {
            Ok(repo) => {
                if repo.head().is_err() {
                    // Remoto vacío: la primera confirmación crea `main`.
                    repo.set_head(&format!("refs/heads/{RAMA_POR_DEFECTO}"))
                        .map_err(local)?;
                }
                Ok(repo)
            }
            Err(error) => {
                // Un clon fallido deja la carpeta a medias: se borra para que
                // el próximo intento empiece limpio.
                let _ = fs::remove_dir_all(&self.directorio);
                Err(clasificar_error_de_red(&error))
            }
        }
    }

    fn traer_e_integrar(&self, repo: &Repository) -> Result<(), ErrorTransporteGit> {
        let mut remoto = repo.find_remote(REMOTO).map_err(local)?;
        remoto
            .fetch::<&str>(&[], Some(&mut self.opciones_fetch()), None)
            .map_err(|e| clasificar_error_de_red(&e))?;
        drop(remoto);
        integrar_remoto(repo)
    }

    fn confirmar(&self, repo: &Repository) -> Result<(), ErrorTransporteGit> {
        let mut indice = repo.index().map_err(local)?;
        let arbol_id = indice.write_tree().map_err(local)?;
        let padre = commit_de_head(repo)?
            .map(|oid| repo.find_commit(oid))
            .transpose()
            .map_err(local)?;

        if padre.as_ref().map(|p| p.tree_id()) == Some(arbol_id) {
            return Ok(());
        }
        // Un remoto vacío y nada enviado: no se crea un commit vacío.
        if padre.is_none() && indice.is_empty() {
            return Ok(());
        }

        let arbol = repo.find_tree(arbol_id).map_err(local)?;
        let firma = self.firma()?;
        let padres: Vec<&git2::Commit> = padre.iter().collect();
        repo.commit(
            Some("HEAD"),
            &firma,
            &firma,
            &format!("Lotes de {}", self.dispositivo),
            &arbol,
            &padres,
        )
        .map_err(local)?;
        Ok(())
    }

    fn empujar(&self, repo: &Repository, rama: &str) -> Result<Empuje, ErrorTransporteGit> {
        let mut rechazos: Vec<String> = Vec::new();
        let resultado = {
            let mut callbacks = self.callbacks();
            callbacks.push_update_reference(|_referencia, estado| {
                if let Some(motivo) = estado {
                    rechazos.push(motivo.to_string());
                }
                Ok(())
            });
            let mut opciones = PushOptions::new();
            opciones.remote_callbacks(callbacks);

            let mut remoto = repo.find_remote(REMOTO).map_err(local)?;
            let refspec = format!("refs/heads/{rama}:refs/heads/{rama}");
            remoto.push(&[refspec.as_str()], Some(&mut opciones))
        };

        match resultado {
            Ok(()) if rechazos.is_empty() => {
                // Deja la referencia remota al día sin otra ida a la red.
                if let Some(publicado) = commit_de_head(repo)? {
                    repo.reference(
                        &format!("refs/remotes/{REMOTO}/{rama}"),
                        publicado,
                        true,
                        "publicar lotes",
                    )
                    .map_err(local)?;
                }
                Ok(Empuje::Aceptado)
            }
            Ok(()) => Ok(Empuje::Rechazado),
            Err(error) if es_rechazo_por_cambio(&error) => Ok(Empuje::Rechazado),
            Err(error) => Err(clasificar_error_de_red(&error)),
        }
    }

    fn commit_remoto(
        &self,
        repo: &Repository,
        rama: &str,
    ) -> Result<Option<Oid>, ErrorTransporteGit> {
        match repo.find_reference(&format!("refs/remotes/{REMOTO}/{rama}")) {
            Ok(referencia) => Ok(referencia.target()),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(None),
            Err(e) => Err(local(e)),
        }
    }

    fn leer_lotes_ajenos(
        &self,
        lotes_ya_leidos: &[String],
    ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteGit> {
        let leidos: HashSet<&str> = lotes_ya_leidos.iter().map(String::as_str).collect();
        let raiz = self.directorio.join(CARPETA_DISPOSITIVOS);
        if !raiz.exists() {
            return Ok(Vec::new());
        }

        let mut lotes = Vec::new();
        for carpeta in fs::read_dir(&raiz).map_err(local)? {
            let carpeta = carpeta.map_err(local)?;
            if !carpeta.file_type().map_err(local)?.is_dir() {
                continue;
            }
            let dispositivo = carpeta.file_name().to_string_lossy().into_owned();
            if dispositivo == self.dispositivo {
                continue;
            }
            for archivo in fs::read_dir(carpeta.path()).map_err(local)? {
                let ruta = archivo.map_err(local)?.path();
                if ruta.extension().and_then(|e| e.to_str()) != Some(EXTENSION_LOTE) {
                    // Los temporales de un lote a medio escribir no cuentan.
                    continue;
                }
                let Some(id) = ruta.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if leidos.contains(id) {
                    continue;
                }
                lotes.push(LoteSincronizacion {
                    id: id.to_string(),
                    dispositivo_origen: dispositivo.clone(),
                    contenido: fs::read(&ruta).map_err(local)?,
                });
            }
        }

        lotes.sort_by(|a, b| (&a.dispositivo_origen, &a.id).cmp(&(&b.dispositivo_origen, &b.id)));
        Ok(lotes)
    }

    // --- Red y credenciales ------------------------------------------------

    fn callbacks(&self) -> RemoteCallbacks<'_> {
        let mut callbacks = RemoteCallbacks::new();
        let mut intentos = 0;
        callbacks.credentials(move |_url, _usuario_en_url, permitidos| {
            intentos += 1;
            // libgit2 vuelve a pedir credenciales cada vez que el remoto las
            // rechaza. Al segundo pedido ya se sabe que no sirven.
            if intentos > 1 {
                return Err(error_de_credenciales("el remoto rechazó las credenciales"));
            }
            match &self.credenciales {
                Some(c) if permitidos.contains(CredentialType::USER_PASS_PLAINTEXT) => {
                    Cred::userpass_plaintext(&c.usuario, &c.token)
                }
                Some(_) => Err(error_de_credenciales(
                    "el remoto pide un tipo de credencial que no es usuario y token",
                )),
                None => Err(error_de_credenciales(
                    "el remoto pide credenciales y no hay ninguna configurada",
                )),
            }
        });
        callbacks
    }

    fn opciones_fetch(&self) -> FetchOptions<'_> {
        let mut opciones = FetchOptions::new();
        opciones.remote_callbacks(self.callbacks());
        opciones
    }

    fn firma(&self) -> Result<Signature<'static>, ErrorTransporteGit> {
        // Una firma propia de la app: no usa la identidad Git de la persona.
        Signature::now(
            &format!("Cuentas Claras ({})", self.dispositivo),
            "sincronizacion@cuentas-claras.invalid",
        )
        .map_err(local)
    }
}

impl TransporteSincronizacion for TransporteGit {
    fn traer(
        &mut self,
        lotes_ya_leidos: &[String],
    ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteSincronizacion> {
        TransporteGit::traer(self, lotes_ya_leidos).map_err(error_transporte_git)
    }

    fn enviar(&mut self, lote: &LoteSincronizacion) -> Result<(), ErrorTransporteSincronizacion> {
        TransporteGit::enviar(self, lote).map_err(error_transporte_git)
    }

    fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion> {
        TransporteGit::publicar(self).map_err(error_transporte_git)
    }
}

fn error_transporte_git(error: ErrorTransporteGit) -> ErrorTransporteSincronizacion {
    match error {
        ErrorTransporteGit::DestinoInaccesible(_) => {
            ErrorTransporteSincronizacion::DestinoInaccesible
        }

        ErrorTransporteGit::CredencialesRechazadas(_) => {
            ErrorTransporteSincronizacion::CredencialesRechazadas
        }

        ErrorTransporteGit::RemotoCambio => ErrorTransporteSincronizacion::RemotoCambio,

        ErrorTransporteGit::LoteDistinto(_) | ErrorTransporteGit::Local(_) => {
            ErrorTransporteSincronizacion::Interno
        }
    }
}

enum Empuje {
    Aceptado,
    Rechazado,
}

// --- Funciones auxiliares ---------------------------------------------------

/// Integra `origin/<rama>` en la rama local. Como cada dispositivo solo
/// escribe en su carpeta, la fusión nunca tiene conflictos.
fn integrar_remoto(repo: &Repository) -> Result<(), ErrorTransporteGit> {
    let mut rama = rama_actual(repo)?;
    let mut remota = repo.find_reference(&format!("refs/remotes/{REMOTO}/{rama}"));

    // Rama local sin commits y el remoto usa otro nombre (por ejemplo,
    // `master`): se adopta la del remoto.
    if remota.is_err() && commit_de_head(repo)?.is_none() {
        for candidata in [RAMA_POR_DEFECTO, "master"] {
            if let Ok(r) = repo.find_reference(&format!("refs/remotes/{REMOTO}/{candidata}")) {
                rama = candidata.to_string();
                repo.set_head(&format!("refs/heads/{rama}"))
                    .map_err(local)?;
                remota = Ok(r);
                break;
            }
        }
    }

    let Ok(remota) = remota else {
        // El remoto todavía no tiene esa rama: no hay nada que integrar.
        return Ok(());
    };
    let anotado = repo.reference_to_annotated_commit(&remota).map_err(local)?;
    let commit_remoto = anotado.id();

    let Some(commit_local) = commit_de_head(repo)? else {
        // Sin commits locales: la rama local arranca en el commit remoto.
        repo.reference(
            &format!("refs/heads/{rama}"),
            commit_remoto,
            true,
            "traer lotes",
        )
        .map_err(local)?;
        repo.set_head(&format!("refs/heads/{rama}"))
            .map_err(local)?;
        repo.checkout_head(Some(CheckoutBuilder::new().force()))
            .map_err(local)?;
        return Ok(());
    };

    let (analisis, _) = repo.merge_analysis(&[&anotado]).map_err(local)?;
    if analisis.is_up_to_date() {
        return Ok(());
    }
    if analisis.is_fast_forward() {
        repo.find_reference(&format!("refs/heads/{rama}"))
            .and_then(|mut r| r.set_target(commit_remoto, "traer lotes"))
            .map_err(local)?;
        repo.checkout_head(Some(CheckoutBuilder::new().force()))
            .map_err(local)?;
        return Ok(());
    }

    // Los dos lados avanzaron: commit de fusión con los dos padres.
    repo.merge(&[&anotado], None, Some(CheckoutBuilder::new().force()))
        .map_err(local)?;
    let mut indice = repo.index().map_err(local)?;
    if indice.has_conflicts() {
        // No debería pasar: cada dispositivo escribe solo en su carpeta.
        repo.cleanup_state().map_err(local)?;
        return Err(ErrorTransporteGit::Local(
            "la fusión con el remoto tuvo conflictos".to_string(),
        ));
    }
    let arbol = repo
        .find_tree(indice.write_tree().map_err(local)?)
        .map_err(local)?;
    let firma =
        Signature::now("Cuentas Claras", "sincronizacion@cuentas-claras.invalid").map_err(local)?;
    let padre_local = repo.find_commit(commit_local).map_err(local)?;
    let padre_remoto = repo.find_commit(commit_remoto).map_err(local)?;
    repo.commit(
        Some("HEAD"),
        &firma,
        &firma,
        "Integrar lotes de otros dispositivos",
        &arbol,
        &[&padre_local, &padre_remoto],
    )
    .map_err(local)?;
    repo.cleanup_state().map_err(local)?;
    Ok(())
}

/// Commit al que apunta HEAD, o `None` si la rama todavía no tiene commits.
fn commit_de_head(repo: &Repository) -> Result<Option<Oid>, ErrorTransporteGit> {
    match repo.head() {
        Ok(head) => Ok(head.target()),
        Err(e) if matches!(e.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => Ok(None),
        Err(e) => Err(local(e)),
    }
}

/// Nombre de la rama local, aunque todavía no tenga commits.
fn rama_actual(repo: &Repository) -> Result<String, ErrorTransporteGit> {
    let head = repo.find_reference("HEAD").map_err(local)?;
    let destino = head
        .symbolic_target()
        .ok()
        .flatten()
        .unwrap_or("refs/heads/main")
        .to_string();
    Ok(destino
        .strip_prefix("refs/heads/")
        .unwrap_or(RAMA_POR_DEFECTO)
        .to_string())
}

fn ruta_relativa_lote(dispositivo: &str, lote_id: &str) -> PathBuf {
    Path::new(CARPETA_DISPOSITIVOS)
        .join(dispositivo)
        .join(format!("{lote_id}.{EXTENSION_LOTE}"))
}

/// Escribe primero a un nombre temporal y luego renombra, para que nadie
/// lea un lote a medio escribir.
fn escribir_con_renombre(ruta: &Path, contenido: &[u8]) -> Result<(), ErrorTransporteGit> {
    let carpeta = ruta
        .parent()
        .ok_or_else(|| ErrorTransporteGit::Local("ruta de lote sin carpeta".to_string()))?;
    fs::create_dir_all(carpeta).map_err(local)?;
    let temporal = ruta.with_extension(format!("{EXTENSION_LOTE}.tmp"));
    fs::write(&temporal, contenido).map_err(local)?;
    fs::rename(&temporal, ruta).map_err(local)
}

/// Solo letras, números, `-`, `_` y `.`: el nombre se usa como carpeta o
/// archivo dentro del repositorio.
fn nombre_valido(nombre: &str) -> bool {
    !nombre.is_empty()
        && nombre != "."
        && nombre != ".."
        && nombre
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn error_de_credenciales(mensaje: &str) -> git2::Error {
    git2::Error::new(ErrorCode::Auth, ErrorClass::Http, mensaje)
}

/// El push fue rechazado porque el remoto tiene commits que la copia local
/// no tiene.
fn es_rechazo_por_cambio(error: &git2::Error) -> bool {
    matches!(error.code(), ErrorCode::NotFastForward)
        || error.message().contains("non-fast-forward")
        || error.message().contains("fetch first")
}

/// Convierte un error de una operación de red en el tipo que la app sabe
/// explicar: credenciales rechazadas o destino inaccesible.
pub fn clasificar_error_de_red(error: &git2::Error) -> ErrorTransporteGit {
    let mensaje = error.message().to_string();
    let texto = mensaje.to_lowercase();
    let es_de_credenciales = error.code() == ErrorCode::Auth
        || texto.contains("authentication")
        || texto.contains("credenciales")
        || texto.contains("401")
        || texto.contains("403");
    if es_de_credenciales {
        ErrorTransporteGit::CredencialesRechazadas(mensaje)
    } else {
        ErrorTransporteGit::DestinoInaccesible(mensaje)
    }
}

fn local(error: impl std::fmt::Display) -> ErrorTransporteGit {
    ErrorTransporteGit::Local(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Un repositorio bare en un directorio temporal hace de remoto, sin red.
    struct Escenario {
        _tmp: TempDir,
        remoto: PathBuf,
        raiz: PathBuf,
    }

    impl Escenario {
        fn nuevo() -> Self {
            let tmp = TempDir::new().unwrap();
            let remoto = tmp.path().join("remoto.git");
            Repository::init_bare(&remoto).unwrap();
            let raiz = tmp.path().to_path_buf();
            Self {
                _tmp: tmp,
                remoto,
                raiz,
            }
        }

        fn dispositivo(&self, nombre: &str) -> TransporteGit {
            TransporteGit::nuevo(
                self.remoto.to_string_lossy().into_owned(),
                self.raiz.join(format!("copia-{nombre}")),
                nombre,
                None,
            )
            .unwrap()
        }
    }

    /// `init_bare` deja HEAD en `master` y la app publica en `main`.
    fn clonar_main(remoto: &Path, destino: &Path) {
        RepoBuilder::new()
            .branch("main")
            .clone(&remoto.to_string_lossy(), destino)
            .unwrap();
    }

    fn lote(dispositivo: &str, id: &str, contenido: &str) -> LoteSincronizacion {
        LoteSincronizacion {
            id: id.to_string(),
            dispositivo_origen: dispositivo.to_string(),
            contenido: contenido.as_bytes().to_vec(),
        }
    }

    #[test]
    fn traer_de_un_remoto_vacio_no_devuelve_nada() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");

        assert_eq!(laptop.traer(&[]).unwrap(), vec![]);
        // Publicar sin nada enviado tampoco falla ni crea commits.
        laptop.publicar().unwrap();
    }

    #[test]
    fn un_lote_publicado_llega_al_otro_dispositivo() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");
        let mut telefono = escenario.dispositivo("telefono");

        laptop.traer(&[]).unwrap();
        laptop.enviar(&lote("laptop", "0001", "cifrado-1")).unwrap();
        laptop.publicar().unwrap();

        assert_eq!(
            telefono.traer(&[]).unwrap(),
            vec![lote("laptop", "0001", "cifrado-1")]
        );
    }

    #[test]
    fn traer_no_devuelve_los_lotes_propios_ni_los_ya_leidos() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");
        let mut telefono = escenario.dispositivo("telefono");

        laptop.enviar(&lote("laptop", "0001", "a")).unwrap();
        laptop.enviar(&lote("laptop", "0002", "b")).unwrap();
        laptop.publicar().unwrap();

        // Los propios nunca vuelven.
        assert_eq!(laptop.traer(&[]).unwrap(), vec![]);
        // Solo vuelve lo que este dispositivo todavía no leyó (RNF-10).
        assert_eq!(
            telefono.traer(&["0001".to_string()]).unwrap(),
            vec![lote("laptop", "0002", "b")]
        );
    }

    #[test]
    fn publicar_reintenta_si_el_remoto_cambio_mientras_tanto() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");
        let mut telefono = escenario.dispositivo("telefono");
        // Los dos clonan el remoto vacío antes de que nadie publique.
        laptop.traer(&[]).unwrap();
        telefono.traer(&[]).unwrap();

        laptop
            .enviar(&lote("laptop", "0001", "de la laptop"))
            .unwrap();
        laptop.publicar().unwrap();

        // El teléfono publica sin haber traído lo de la laptop: su copia
        // está atrasada y el push directo sería rechazado.
        telefono
            .enviar(&lote("telefono", "0001", "del telefono"))
            .unwrap();
        telefono.publicar().unwrap();

        // Nada se perdió: cada uno ve el lote del otro.
        assert_eq!(
            laptop.traer(&[]).unwrap(),
            vec![lote("telefono", "0001", "del telefono")]
        );
        assert_eq!(
            telefono.traer(&[]).unwrap(),
            vec![lote("laptop", "0001", "de la laptop")]
        );
    }

    #[test]
    fn los_dos_ordenes_de_sincronizacion_terminan_igual() {
        for laptop_primero in [true, false] {
            let escenario = Escenario::nuevo();
            let mut laptop = escenario.dispositivo("laptop");
            let mut telefono = escenario.dispositivo("telefono");
            laptop.enviar(&lote("laptop", "l1", "L1")).unwrap();
            telefono.enviar(&lote("telefono", "t1", "T1")).unwrap();

            let (primero, segundo) = if laptop_primero {
                (&mut laptop, &mut telefono)
            } else {
                (&mut telefono, &mut laptop)
            };
            primero.publicar().unwrap();
            segundo.publicar().unwrap();

            assert_eq!(
                laptop.traer(&[]).unwrap(),
                vec![lote("telefono", "t1", "T1")]
            );
            assert_eq!(
                telefono.traer(&[]).unwrap(),
                vec![lote("laptop", "l1", "L1")]
            );
        }
    }

    #[test]
    fn enviar_dos_veces_el_mismo_lote_no_hace_nada() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");

        laptop.enviar(&lote("laptop", "0001", "a")).unwrap();
        laptop.enviar(&lote("laptop", "0001", "a")).unwrap();
        laptop.publicar().unwrap();
        laptop.publicar().unwrap();
    }

    #[test]
    fn un_lote_no_se_reescribe_con_otro_contenido() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");

        laptop.enviar(&lote("laptop", "0001", "a")).unwrap();
        assert_eq!(
            laptop.enviar(&lote("laptop", "0001", "otro")),
            Err(ErrorTransporteGit::LoteDistinto("0001".to_string()))
        );
    }

    #[test]
    fn solo_escribe_en_la_carpeta_de_este_dispositivo() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");

        assert!(matches!(
            laptop.enviar(&lote("telefono", "0001", "a")),
            Err(ErrorTransporteGit::Local(_))
        ));
    }

    #[test]
    fn el_repositorio_solo_guarda_el_contenido_del_lote() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");
        laptop
            .enviar(&lote("laptop", "0001", "bytes cifrados"))
            .unwrap();
        laptop.publicar().unwrap();

        // Un clon independiente ve exactamente un archivo, con el contenido
        // tal cual se envió.
        let clon = escenario.raiz.join("clon-independiente");
        clonar_main(&escenario.remoto, &clon);
        let archivo = clon.join("dispositivos").join("laptop").join("0001.lote");
        assert_eq!(fs::read(archivo).unwrap(), b"bytes cifrados");
    }

    #[test]
    fn un_remoto_que_no_existe_es_destino_inaccesible() {
        let escenario = Escenario::nuevo();
        let mut laptop = TransporteGit::nuevo(
            escenario
                .raiz
                .join("no-existe.git")
                .to_string_lossy()
                .into_owned(),
            escenario.raiz.join("copia"),
            "laptop",
            None,
        )
        .unwrap();

        assert!(matches!(
            laptop.traer(&[]),
            Err(ErrorTransporteGit::DestinoInaccesible(_))
        ));
        // El clon fallido no deja una carpeta a medias.
        assert!(!escenario.raiz.join("copia").exists());
    }

    #[test]
    fn la_copia_local_sigue_al_remoto_si_cambia_la_url() {
        let escenario = Escenario::nuevo();
        let mut laptop = escenario.dispositivo("laptop");
        laptop.enviar(&lote("laptop", "0001", "a")).unwrap();
        laptop.publicar().unwrap();

        let otro = escenario.raiz.join("otro.git");
        Repository::init_bare(&otro).unwrap();
        let mut laptop = TransporteGit::nuevo(
            otro.to_string_lossy().into_owned(),
            escenario.raiz.join("copia-laptop"),
            "laptop",
            None,
        )
        .unwrap();
        laptop.publicar().unwrap();

        let clon = escenario.raiz.join("clon-otro");
        clonar_main(&otro, &clon);
        assert!(clon.join("dispositivos/laptop/0001.lote").exists());
    }

    #[test]
    fn un_error_de_autenticacion_es_credenciales_rechazadas() {
        let error = error_de_credenciales("el remoto rechazó las credenciales");
        assert!(matches!(
            clasificar_error_de_red(&error),
            ErrorTransporteGit::CredencialesRechazadas(_)
        ));

        let error = git2::Error::new(
            ErrorCode::GenericError,
            ErrorClass::Http,
            "unexpected http status code: 403",
        );
        assert!(matches!(
            clasificar_error_de_red(&error),
            ErrorTransporteGit::CredencialesRechazadas(_)
        ));
    }

    #[test]
    fn un_error_de_red_es_destino_inaccesible() {
        let error = git2::Error::new(
            ErrorCode::GenericError,
            ErrorClass::Net,
            "failed to resolve address for github.com",
        );
        assert!(matches!(
            clasificar_error_de_red(&error),
            ErrorTransporteGit::DestinoInaccesible(_)
        ));
    }

    #[test]
    fn el_token_no_aparece_al_depurar_las_credenciales() {
        let credenciales = CredencialesGit {
            usuario: "beto".to_string(),
            token: "ghp_secreto".to_string(),
        };
        assert!(!format!("{credenciales:?}").contains("ghp_secreto"));
    }

    #[test]
    fn rechaza_nombres_de_dispositivo_que_salen_de_su_carpeta() {
        for nombre in ["", "..", "a/b", "a\\b", "con espacio"] {
            assert!(
                TransporteGit::nuevo("x", "y", nombre, None).is_err(),
                "{nombre}"
            );
        }
    }
}
