use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};

use crate::dominio::Usuario;

use super::puertos::{
    Amistad, Cambio, EmisorTokens, ErrorHasher, ErrorRegistrarGastoIdempotente,
    ErrorRepositorioAmistades, ErrorRepositorioGastos, ErrorRepositorioGrupos,
    ErrorRepositorioMiembros, ErrorRepositorioRegistroCambios, ErrorRepositorioUsuarios,
    ErrorToken, EstadoMiembro, GastoGrupo, GeneradorIds, Grupo, HasherContrasenas, IdentidadToken,
    LoteCambios, Miembro, ParteGasto, Reloj, RepositorioAmistades, RepositorioGastos,
    RepositorioGrupos, RepositorioMiembros, RepositorioRegistroCambios, RepositorioUsuarios,
    ResultadoRegistrarGasto, RolMiembro, TokenEmitido,
};

/// Repositorio de usuarios completamente en memoria.
///
/// Permite probar los casos de uso sin Postgres.
#[derive(Debug, Default)]
pub struct RepositorioUsuariosMemoria {
    usuarios: Mutex<Vec<Usuario>>,
}

impl RepositorioUsuariosMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Ayuda exclusiva para pruebas.
    ///
    /// Permite inspeccionar lo que realmente quedó almacenado.
    pub fn usuarios(&self) -> Vec<Usuario> {
        self.usuarios
            .lock()
            .expect("el mutex del repositorio fue envenenado")
            .clone()
    }
}

#[async_trait]
impl RepositorioUsuarios for RepositorioUsuariosMemoria {
    async fn buscar_por_id(&self, id: &str) -> Result<Option<Usuario>, ErrorRepositorioUsuarios> {
        let usuarios = self
            .usuarios
            .lock()
            .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        Ok(usuarios.iter().find(|usuario| usuario.id() == id).cloned())
    }

    async fn buscar_por_nombre_usuario(
        &self,
        nombre_usuario: &str,
    ) -> Result<Option<Usuario>, ErrorRepositorioUsuarios> {
        let usuarios = self
            .usuarios
            .lock()
            .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        Ok(usuarios
            .iter()
            .find(|usuario| usuario.nombre_usuario() == nombre_usuario)
            .cloned())
    }

    async fn buscar_por_correo(
        &self,
        correo: &str,
    ) -> Result<Option<Usuario>, ErrorRepositorioUsuarios> {
        // Aunque dominio almacena el correo normalizado,
        // este fake también compara ignorando mayúsculas
        // para reproducir la regla del repositorio real.
        let correo = correo.trim().to_lowercase();

        let usuarios = self
            .usuarios
            .lock()
            .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        Ok(usuarios
            .iter()
            .find(|usuario| usuario.correo() == correo)
            .cloned())
    }

    async fn guardar(&self, usuario: &Usuario) -> Result<(), ErrorRepositorioUsuarios> {
        let mut usuarios = self
            .usuarios
            .lock()
            .map_err(|_| ErrorRepositorioUsuarios::Interno)?;

        if usuarios
            .iter()
            .any(|existente| existente.nombre_usuario() == usuario.nombre_usuario())
        {
            return Err(ErrorRepositorioUsuarios::NombreUsuarioDuplicado);
        }

        if usuarios
            .iter()
            .any(|existente| existente.correo().eq_ignore_ascii_case(usuario.correo()))
        {
            return Err(ErrorRepositorioUsuarios::CorreoDuplicado);
        }

        usuarios.push(usuario.clone());

        Ok(())
    }
}

/// Hasher falso para pruebas.
///
/// NO es criptográfico y nunca se utilizará en producción.
/// Solo permite comprobar que los casos de uso trabajan
/// mediante el puerto y no almacenan la contraseña en texto plano.
#[derive(Debug, Default)]
pub struct HasherContrasenasFalso;

impl HasherContrasenasFalso {
    pub fn nuevo() -> Self {
        Self
    }

    /// Genera un valor determinista que no contiene
    /// directamente la contraseña.
    fn hash_falso(contrasena: &str) -> String {
        let mut hasher = DefaultHasher::new();

        contrasena.hash(&mut hasher);

        format!("hash-prueba-{:x}", hasher.finish())
    }
}

impl HasherContrasenas for HasherContrasenasFalso {
    fn hashear(&self, contrasena: &str) -> Result<String, ErrorHasher> {
        Ok(Self::hash_falso(contrasena))
    }

    fn verificar(&self, contrasena: &str, hash: &str) -> Result<bool, ErrorHasher> {
        Ok(Self::hash_falso(contrasena) == hash)
    }
}

/// Reloj controlable utilizado por las pruebas.
#[derive(Debug, Clone)]
pub struct RelojFalso {
    ahora: String,
}

impl RelojFalso {
    pub fn nuevo(ahora: impl Into<String>) -> Self {
        Self {
            ahora: ahora.into(),
        }
    }
}

impl Reloj for RelojFalso {
    fn ahora(&self) -> String {
        self.ahora.clone()
    }
}

/// Generador de identificadores controlado.
///
/// Cada llamada devuelve el siguiente ID configurado.
#[derive(Debug)]
pub struct GeneradorIdsFalso {
    ids: Mutex<VecDeque<String>>,
}

impl GeneradorIdsFalso {
    pub fn nuevo(ids: Vec<String>) -> Self {
        Self {
            ids: Mutex::new(ids.into()),
        }
    }
}

impl GeneradorIds for GeneradorIdsFalso {
    fn generar(&self) -> String {
        self.ids
            .lock()
            .expect("el generador de IDs fue envenenado")
            .pop_front()
            .expect("no quedan IDs configurados en el fake")
    }
}

/// Información privada asociada a un token falso.
#[derive(Debug, Clone)]
struct TokenGuardado {
    usuario_id: String,
    vence_en: DateTime<Utc>,
}

/// Emisor de tokens en memoria.
///
/// No genera JWT reales. Mantiene los tokens emitidos
/// dentro de un HashMap para que las pruebas puedan
/// distinguir tokens válidos, alterados y vencidos.
#[derive(Debug)]
pub struct EmisorTokensFalso {
    vigencia_minutos: i64,
    contador: AtomicUsize,
    tokens: Mutex<HashMap<String, TokenGuardado>>,
}

impl EmisorTokensFalso {
    pub fn nuevo(vigencia_minutos: i64) -> Self {
        Self {
            vigencia_minutos,
            contador: AtomicUsize::new(0),
            tokens: Mutex::new(HashMap::new()),
        }
    }

    fn parsear_fecha(texto: &str) -> Result<DateTime<Utc>, ErrorToken> {
        DateTime::parse_from_rfc3339(texto)
            .map(|fecha| fecha.with_timezone(&Utc))
            .map_err(|_| ErrorToken::Interno)
    }
}

impl EmisorTokens for EmisorTokensFalso {
    fn emitir(&self, usuario_id: &str, ahora: &str) -> Result<TokenEmitido, ErrorToken> {
        let ahora = Self::parsear_fecha(ahora)?;

        let vence_en = ahora + Duration::minutes(self.vigencia_minutos);

        let numero = self.contador.fetch_add(1, Ordering::SeqCst);

        let token = format!("token-prueba-{numero}");

        self.tokens.lock().map_err(|_| ErrorToken::Interno)?.insert(
            token.clone(),
            TokenGuardado {
                usuario_id: usuario_id.to_string(),
                vence_en,
            },
        );

        Ok(TokenEmitido {
            token,
            vence_en: vence_en.to_rfc3339(),
        })
    }

    fn verificar(&self, token: &str, ahora: &str) -> Result<IdentidadToken, ErrorToken> {
        let ahora = Self::parsear_fecha(ahora)?;

        let tokens = self.tokens.lock().map_err(|_| ErrorToken::Interno)?;

        // Un token que nunca fue emitido se
        // considera alterado o inválido.
        let guardado = tokens.get(token).ok_or(ErrorToken::Invalido)?;

        if ahora >= guardado.vence_en {
            return Err(ErrorToken::Vencido);
        }

        Ok(IdentidadToken {
            usuario_id: guardado.usuario_id.clone(),
        })
    }
}

// Fakes sociales mínimos para pruebas HTTP/autenticación.

#[derive(Debug, Default)]
pub struct RepositorioAmistadesFalso {
    amistades: Mutex<Vec<Amistad>>,
}

impl RepositorioAmistadesFalso {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RepositorioAmistades for RepositorioAmistadesFalso {
    async fn crear(&self, amistad: &Amistad) -> Result<(), ErrorRepositorioAmistades> {
        let mut amistades = self
            .amistades
            .lock()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;
        if amistades.iter().any(|existente| {
            existente.estado == super::puertos::EstadoAmistad::Pendiente
                && amistad.estado == super::puertos::EstadoAmistad::Pendiente
                && ((existente.emisor_id == amistad.emisor_id
                    && existente.destinatario_id == amistad.destinatario_id)
                    || (existente.emisor_id == amistad.destinatario_id
                        && existente.destinatario_id == amistad.emisor_id))
        }) {
            return Err(ErrorRepositorioAmistades::InvitacionPendienteDuplicada);
        }
        amistades.push(amistad.clone());
        Ok(())
    }

    async fn actualizar_estado(
        &self,
        id: &str,
        estado_esperado: super::puertos::EstadoAmistad,
        estado: super::puertos::EstadoAmistad,
    ) -> Result<bool, ErrorRepositorioAmistades> {
        let mut amistades = self
            .amistades
            .lock()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;
        let Some(amistad) = amistades
            .iter_mut()
            .find(|amistad| amistad.id == id && amistad.estado == estado_esperado)
        else {
            return Ok(false);
        };
        amistad.estado = estado;
        Ok(true)
    }

    async fn buscar_por_id(&self, id: &str) -> Result<Option<Amistad>, ErrorRepositorioAmistades> {
        let amistades = self
            .amistades
            .lock()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;
        Ok(amistades.iter().find(|amistad| amistad.id == id).cloned())
    }

    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Amistad>, ErrorRepositorioAmistades> {
        let amistades = self
            .amistades
            .lock()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;
        Ok(amistades
            .iter()
            .filter(|amistad| {
                amistad.emisor_id == usuario_id || amistad.destinatario_id == usuario_id
            })
            .cloned()
            .collect())
    }

    async fn son_amigos(
        &self,
        usuario_a: &str,
        usuario_b: &str,
    ) -> Result<bool, ErrorRepositorioAmistades> {
        let amistades = self
            .amistades
            .lock()
            .map_err(|_| ErrorRepositorioAmistades::Interno)?;
        Ok(amistades.iter().any(|amistad| {
            amistad.estado == super::puertos::EstadoAmistad::Aceptada
                && ((amistad.emisor_id == usuario_a && amistad.destinatario_id == usuario_b)
                    || (amistad.emisor_id == usuario_b && amistad.destinatario_id == usuario_a))
        }))
    }
}

#[derive(Debug, Default)]
pub struct RepositorioGruposFalso {
    grupos: Mutex<Vec<Grupo>>,
}

impl RepositorioGruposFalso {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RepositorioGrupos for RepositorioGruposFalso {
    async fn crear(&self, grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos> {
        let mut grupos = self
            .grupos
            .lock()
            .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        grupos.push(grupo.clone());

        Ok(())
    }

    async fn buscar_por_id(&self, id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos> {
        let grupos = self
            .grupos
            .lock()
            .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        Ok(grupos.iter().find(|grupo| grupo.id == id).cloned())
    }

    async fn listar_por_miembro(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Grupo>, ErrorRepositorioGrupos> {
        let grupos = self
            .grupos
            .lock()
            .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        // Para este fake podemos identificar directamente
        // los grupos creados por el usuario.
        //
        // Las membresías invitadas se prueban mediante
        // RepositorioMiembrosFalso.
        Ok(grupos
            .iter()
            .filter(|grupo| grupo.creador_id == usuario_id)
            .cloned()
            .collect())
    }
}

#[derive(Debug, Default)]
pub struct RepositorioMiembrosFalso {
    miembros: Mutex<Vec<Miembro>>,
}

impl RepositorioMiembrosFalso {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RepositorioMiembros for RepositorioMiembrosFalso {
    async fn invitar(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        rol: RolMiembro,
    ) -> Result<(), ErrorRepositorioMiembros> {
        let mut miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        // No permitimos dos relaciones para el mismo
        // usuario dentro del mismo grupo.
        if miembros
            .iter()
            .any(|miembro| miembro.grupo_id == grupo_id && miembro.usuario_id == usuario_id)
        {
            return Err(ErrorRepositorioMiembros::YaEsMiembro);
        }

        miembros.push(Miembro {
            grupo_id: grupo_id.to_string(),
            usuario_id: usuario_id.to_string(),
            rol,
            estado: EstadoMiembro::Invitado,
            fecha_alta: "2026-11-07T15:00:00Z".to_string(),
            fecha_actualizacion: "2026-11-07T15:00:00Z".to_string(),
        });

        Ok(())
    }

    async fn responder(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        aceptar: bool,
    ) -> Result<(), ErrorRepositorioMiembros> {
        let mut miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        let miembro = miembros
            .iter_mut()
            .find(|miembro| miembro.grupo_id == grupo_id && miembro.usuario_id == usuario_id)
            .ok_or(ErrorRepositorioMiembros::Interno)?;

        miembro.estado = if aceptar {
            EstadoMiembro::Aceptado
        } else {
            EstadoMiembro::Rechazado
        };

        miembro.fecha_actualizacion = "2026-11-07T15:00:00Z".to_string();

        Ok(())
    }

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
        let miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(miembros
            .iter()
            .filter(|miembro| miembro.grupo_id == grupo_id)
            .cloned()
            .collect())
    }

    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
        let miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(miembros
            .iter()
            .filter(|miembro| miembro.usuario_id == usuario_id)
            .cloned()
            .collect())
    }

    async fn es_miembro_aceptado(
        &self,
        grupo_id: &str,
        usuario_id: &str,
    ) -> Result<bool, ErrorRepositorioMiembros> {
        let miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(miembros.iter().any(|miembro| {
            miembro.grupo_id == grupo_id
                && miembro.usuario_id == usuario_id
                && miembro.estado == EstadoMiembro::Aceptado
        }))
    }
}

#[derive(Debug, Default)]
struct EstadoRepositorioGastosFalso {
    gastos: Vec<(GastoGrupo, Vec<ParteGasto>)>,

    idempotencias: HashMap<(String, String), (String, GastoGrupo, Vec<ParteGasto>)>,
}

#[derive(Debug, Default)]
pub struct RepositorioGastosFalso {
    estado: Mutex<EstadoRepositorioGastosFalso>,
}

impl RepositorioGastosFalso {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RepositorioGastos for RepositorioGastosFalso {
    async fn registrar(
        &self,
        gasto: &GastoGrupo,
        partes: &[ParteGasto],
    ) -> Result<(), ErrorRepositorioGastos> {
        let mut estado = self
            .estado
            .lock()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        estado.gastos.push((gasto.clone(), partes.to_vec()));

        Ok(())
    }

    async fn buscar_por_id(
        &self,
        id: &str,
    ) -> Result<Option<(GastoGrupo, Vec<ParteGasto>)>, ErrorRepositorioGastos> {
        let estado = self
            .estado
            .lock()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        Ok(estado
            .gastos
            .iter()
            .find(|(gasto, _)| gasto.id == id)
            .cloned())
    }

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<GastoGrupo>, ErrorRepositorioGastos> {
        let estado = self
            .estado
            .lock()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        Ok(estado
            .gastos
            .iter()
            .filter(|(gasto, _)| gasto.grupo_id == grupo_id)
            .map(|(gasto, _)| gasto.clone())
            .collect())
    }

    async fn registrar_idempotente(
        &self,
        usuario_id: &str,
        clave_idempotencia: &str,
        huella: &str,
        gasto: &GastoGrupo,
        partes: &[ParteGasto],
    ) -> Result<ResultadoRegistrarGasto, ErrorRegistrarGastoIdempotente> {
        let mut estado = self
            .estado
            .lock()
            .expect("el mutex del repositorio de gastos falso fue envenenado");

        let clave = (usuario_id.to_string(), clave_idempotencia.to_string());

        // ----------------------------------------------------
        // La clave ya fue utilizada.
        // ----------------------------------------------------
        if let Some((huella_anterior, gasto_anterior, partes_anteriores)) =
            estado.idempotencias.get(&clave)
        {
            // Misma clave + datos distintos.
            if huella_anterior != huella {
                return Err(ErrorRegistrarGastoIdempotente::ClaveConDatosDistintos);
            }

            // Misma clave + mismos datos.
            //
            // No insertamos nada nuevamente.
            return Ok(ResultadoRegistrarGasto::YaProcesado(
                Box::new(gasto_anterior.clone()),
                partes_anteriores.clone(),
            ));
        }

        // ----------------------------------------------------
        // Primera vez que vemos esta clave.
        // ----------------------------------------------------

        estado.gastos.push((gasto.clone(), partes.to_vec()));

        estado
            .idempotencias
            .insert(clave, (huella.to_string(), gasto.clone(), partes.to_vec()));

        Ok(ResultadoRegistrarGasto::Creado)
    }
}

#[derive(Debug, Default)]
pub struct RepositorioRegistroCambiosFalso;

impl RepositorioRegistroCambiosFalso {
    pub fn nuevo() -> Self {
        Self
    }
}

#[async_trait]
impl RepositorioRegistroCambios for RepositorioRegistroCambiosFalso {
    async fn leer_cambios(
        &self,
        _usuario_id: &str,
        desde: i64,
        _limite: u32,
    ) -> Result<LoteCambios, ErrorRepositorioRegistroCambios> {
        Ok(LoteCambios {
            cambios: Vec::<Cambio>::new(),
            cursor: desde,
            hay_mas: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn repositorio_compara_correo_sin_mayusculas() {
        let repositorio = RepositorioUsuariosMemoria::nuevo();

        let usuario = Usuario::nuevo(
            "u-1".to_string(),
            "daniela".to_string(),
            "Daniela".to_string(),
            "Daniela@Ejemplo.COM".to_string(),
            "hash".to_string(),
            "2026-11-07T12:00:00Z".to_string(),
        )
        .unwrap();

        repositorio.guardar(&usuario).await.unwrap();

        let encontrado = repositorio
            .buscar_por_correo("DANIELA@EJEMPLO.COM")
            .await
            .unwrap();

        assert!(encontrado.is_some());
    }

    #[test]
    fn token_falso_rechaza_un_token_alterado() {
        let tokens = EmisorTokensFalso::nuevo(60);

        let emitido = tokens.emitir("u-1", "2026-11-07T12:00:00Z").unwrap();

        assert!(
            tokens
                .verificar(
                    &format!("{}-alterado", emitido.token),
                    "2026-11-07T12:10:00Z",
                )
                .is_err()
        );
    }

    #[test]
    fn token_falso_rechaza_un_token_vencido() {
        let tokens = EmisorTokensFalso::nuevo(1);

        let emitido = tokens.emitir("u-1", "2026-11-07T12:00:00Z").unwrap();

        let error = tokens
            .verificar(&emitido.token, "2026-11-07T12:01:00Z")
            .unwrap_err();

        assert_eq!(error, ErrorToken::Vencido);
    }
}
