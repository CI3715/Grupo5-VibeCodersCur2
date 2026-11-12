use thiserror::Error;

/// Estado de una persona dentro de un grupo.
///
/// Un usuario Pendiente todavía NO se considera miembro
/// para efectos de autorización.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoMiembroGrupo {
    Pendiente,
    Aceptado,
    Rechazado,
}

/// Grupo compartido almacenado en el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    id: String,
    nombre: String,
    descripcion: Option<String>,
    moneda: String,
    fecha_actividad: Option<String>,
    administrador_id: String,
}

/// Relación entre un usuario y un grupo.
///
/// La misma estructura representa tanto una invitación pendiente
/// como un miembro aceptado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MiembroGrupo {
    grupo_id: String,
    usuario_id: String,
    nombre_usuario: String,
    estado: EstadoMiembroGrupo,
    administrador: bool,
}

/// Errores propios de grupos y miembros.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorGrupo {
    #[error("El nombre del grupo es obligatorio.")]
    NombreVacio,

    #[error("La moneda del grupo debe ser un código de 3 letras.")]
    MonedaInvalida,

    #[error("La invitación al grupo ya fue respondida.")]
    InvitacionYaRespondida,
}

impl ErrorGrupo {
    /// Campo relacionado con el error, cuando aplica.
    pub fn campo(&self) -> Option<&'static str> {
        match self {
            Self::NombreVacio => Some("nombre"),
            Self::MonedaInvalida => Some("moneda"),
            Self::InvitacionYaRespondida => None,
        }
    }
}

impl Grupo {
    /// Crea un grupo validado.
    ///
    /// La moneda se normaliza a mayúsculas y debe ser
    /// exactamente un código de tres letras.
    pub fn nuevo(
        id: String,
        nombre: String,
        descripcion: Option<String>,
        moneda: String,
        fecha_actividad: Option<String>,
        administrador_id: String,
    ) -> Result<Self, ErrorGrupo> {
        let nombre = nombre.trim();

        if nombre.is_empty() {
            return Err(ErrorGrupo::NombreVacio);
        }

        let moneda = moneda.trim().to_uppercase();

        if moneda.len() != 3
            || !moneda
                .chars()
                .all(|caracter| caracter.is_ascii_alphabetic())
        {
            return Err(ErrorGrupo::MonedaInvalida);
        }

        Ok(Self {
            id,
            nombre: nombre.to_string(),
            descripcion: limpiar_opcional(descripcion),
            moneda,
            fecha_actividad: limpiar_opcional(fecha_actividad),
            administrador_id,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    pub fn descripcion(&self) -> Option<&str> {
        self.descripcion.as_deref()
    }

    pub fn moneda(&self) -> &str {
        &self.moneda
    }

    pub fn fecha_actividad(&self) -> Option<&str> {
        self.fecha_actividad.as_deref()
    }

    pub fn administrador_id(&self) -> &str {
        &self.administrador_id
    }
}

impl MiembroGrupo {
    /// El creador entra inmediatamente como miembro aceptado
    /// y administrador del grupo.
    pub fn creador(grupo_id: String, usuario_id: String, nombre_usuario: String) -> Self {
        Self {
            grupo_id,
            usuario_id,
            nombre_usuario,
            estado: EstadoMiembroGrupo::Aceptado,
            administrador: true,
        }
    }

    /// Una persona invitada comienza como Pendiente.
    ///
    /// Mientras permanezca así no puede leer gastos,
    /// balances ni registrar operaciones en el grupo.
    pub fn invitacion(grupo_id: String, usuario_id: String, nombre_usuario: String) -> Self {
        Self {
            grupo_id,
            usuario_id,
            nombre_usuario,
            estado: EstadoMiembroGrupo::Pendiente,
            administrador: false,
        }
    }

    /// Responde una invitación pendiente.
    ///
    /// Una invitación ya aceptada o rechazada no puede
    /// volver a responderse.
    pub fn responder(&mut self, aceptar: bool) -> Result<(), ErrorGrupo> {
        if self.estado != EstadoMiembroGrupo::Pendiente {
            return Err(ErrorGrupo::InvitacionYaRespondida);
        }

        self.estado = if aceptar {
            EstadoMiembroGrupo::Aceptado
        } else {
            EstadoMiembroGrupo::Rechazado
        };

        Ok(())
    }

    pub fn grupo_id(&self) -> &str {
        &self.grupo_id
    }

    pub fn usuario_id(&self) -> &str {
        &self.usuario_id
    }

    pub fn nombre_usuario(&self) -> &str {
        &self.nombre_usuario
    }

    pub fn estado(&self) -> EstadoMiembroGrupo {
        self.estado
    }

    pub fn es_administrador(&self) -> bool {
        self.administrador
    }

    /// Esta es la comprobación importante para autorización.
    ///
    /// Pendiente y Rechazado devuelven false.
    pub fn esta_aceptado(&self) -> bool {
        self.estado == EstadoMiembroGrupo::Aceptado
    }
}

/// Convierte un texto opcional vacío en None y limpia espacios.
fn limpiar_opcional(valor: Option<String>) -> Option<String> {
    valor.and_then(|texto| {
        let limpio = texto.trim();

        (!limpio.is_empty()).then(|| limpio.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crea_grupo_y_normaliza_moneda() {
        let grupo = Grupo::nuevo(
            "grupo-1".to_string(),
            " Viaje a Mérida ".to_string(),
            Some(" Viaje entre amigos ".to_string()),
            "usd".to_string(),
            Some("Marzo".to_string()),
            "usuario-ana".to_string(),
        )
        .unwrap();

        assert_eq!(grupo.nombre(), "Viaje a Mérida");

        assert_eq!(grupo.moneda(), "USD");

        assert_eq!(grupo.descripcion(), Some("Viaje entre amigos"));
    }

    #[test]
    fn rechaza_nombre_vacio() {
        let error = Grupo::nuevo(
            "grupo-1".to_string(),
            "   ".to_string(),
            None,
            "USD".to_string(),
            None,
            "usuario-ana".to_string(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorGrupo::NombreVacio);

        assert_eq!(error.campo(), Some("nombre"));
    }

    #[test]
    fn rechaza_codigo_de_moneda_invalido() {
        let error = Grupo::nuevo(
            "grupo-1".to_string(),
            "Viaje".to_string(),
            None,
            "US".to_string(),
            None,
            "usuario-ana".to_string(),
        )
        .unwrap_err();

        assert_eq!(error, ErrorGrupo::MonedaInvalida);
    }

    #[test]
    fn creador_es_miembro_aceptado_y_administrador() {
        let miembro = MiembroGrupo::creador(
            "grupo-1".to_string(),
            "usuario-ana".to_string(),
            "ana".to_string(),
        );

        assert!(miembro.esta_aceptado());
        assert!(miembro.es_administrador());
    }

    #[test]
    fn invitado_no_es_miembro_hasta_aceptar() {
        let mut miembro = MiembroGrupo::invitacion(
            "grupo-1".to_string(),
            "usuario-beto".to_string(),
            "beto".to_string(),
        );

        assert!(!miembro.esta_aceptado());

        miembro.responder(true).unwrap();

        assert!(miembro.esta_aceptado());
    }

    #[test]
    fn invitacion_no_se_responde_dos_veces() {
        let mut miembro = MiembroGrupo::invitacion(
            "grupo-1".to_string(),
            "usuario-beto".to_string(),
            "beto".to_string(),
        );

        miembro.responder(false).unwrap();

        let error = miembro.responder(true).unwrap_err();

        assert_eq!(error, ErrorGrupo::InvitacionYaRespondida);
    }
}
