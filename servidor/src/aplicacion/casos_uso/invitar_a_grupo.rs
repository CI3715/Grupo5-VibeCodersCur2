use thiserror::Error;

use crate::aplicacion::{
    casos_uso::autorizacion_grupo::{ErrorAccesoGrupo, obtener_grupo_si_miembro},
    puertos::{
        ErrorRepositorioAmistades, ErrorRepositorioGrupos, ErrorRepositorioMiembros,
        ErrorRepositorioUsuarios, RepositorioAmistades, RepositorioGrupos, RepositorioMiembros,
        RepositorioUsuarios, RolMiembro,
    },
};

/// Solicitud para invitar a una persona al grupo.
///
/// Se utiliza el nombre de usuario exacto.
/// No se busca por correo ni por coincidencias parciales.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudInvitarAGrupo {
    pub nombre_usuario: String,
}

/// Resultado público de una invitación creada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitacionGrupoCreada {
    pub grupo_id: String,
    pub usuario_id: String,
    pub nombre_usuario: String,
}

/// Errores del caso de uso.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorInvitarAGrupo {
    /// También representa que el usuario autenticado
    /// no pertenece al grupo.
    #[error("Grupo no encontrado.")]
    GrupoNoEncontrado,

    #[error("Solo el administrador puede invitar miembros al grupo.")]
    NoAdministrador,

    #[error("Usuario no encontrado.")]
    UsuarioNoEncontrado,

    #[error("Solo se puede invitar a un amigo al grupo.")]
    NoEsAmigo,

    #[error("El usuario ya pertenece al grupo o ya tiene una invitación.")]
    YaEsMiembro,

    #[error(transparent)]
    RepositorioUsuarios(ErrorRepositorioUsuarios),

    #[error(transparent)]
    RepositorioAmistades(ErrorRepositorioAmistades),

    #[error(transparent)]
    RepositorioGrupos(ErrorRepositorioGrupos),

    #[error(transparent)]
    RepositorioMiembros(ErrorRepositorioMiembros),
}

impl ErrorInvitarAGrupo {
    pub fn campo(&self) -> Option<&'static str> {
        match self {
            Self::UsuarioNoEncontrado | Self::NoEsAmigo | Self::YaEsMiembro => {
                Some("nombre_usuario")
            }

            _ => None,
        }
    }
}

/// Invita a un amigo a formar parte de un grupo.
///
/// Reglas:
/// 1. El actor debe ser miembro aceptado.
/// 2. Debe ser administrador.
/// 3. El usuario destino debe existir.
/// 4. No debe ser ya miembro aceptado.
/// 5. Deben ser amigos.
/// 6. Se crea una invitación con rol Miembro.
pub struct InvitarAGrupo<'a, RG, RM, RA, RU>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    RA: RepositorioAmistades + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
{
    grupos: &'a RG,
    miembros: &'a RM,
    amistades: &'a RA,
    usuarios: &'a RU,
}

impl<'a, RG, RM, RA, RU> InvitarAGrupo<'a, RG, RM, RA, RU>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    RA: RepositorioAmistades + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
{
    pub fn nuevo(grupos: &'a RG, miembros: &'a RM, amistades: &'a RA, usuarios: &'a RU) -> Self {
        Self {
            grupos,
            miembros,
            amistades,
            usuarios,
        }
    }

    pub async fn ejecutar(
        &self,
        actor_id: &str,
        grupo_id: &str,
        solicitud: SolicitudInvitarAGrupo,
    ) -> Result<InvitacionGrupoCreada, ErrorInvitarAGrupo> {
        // Primero comprobamos autorización de miembro.
        //
        // Un usuario ajeno y un grupo inexistente deben
        // producir exactamente el mismo resultado externo.
        let grupo = obtener_grupo_si_miembro(self.grupos, self.miembros, grupo_id, actor_id)
            .await
            .map_err(mapear_error_acceso)?;

        // Ser miembro no es suficiente:
        // solamente el administrador puede invitar.
        if grupo.creador_id != actor_id {
            return Err(ErrorInvitarAGrupo::NoAdministrador);
        }

        // La búsqueda es exactamente por nombre de usuario.
        // No convertimos a minúsculas ni hacemos búsqueda parcial.
        let usuario = self
            .usuarios
            .buscar_por_nombre_usuario(&solicitud.nombre_usuario)
            .await
            .map_err(ErrorInvitarAGrupo::RepositorioUsuarios)?
            .ok_or(ErrorInvitarAGrupo::UsuarioNoEncontrado)?;

        // Si ya es miembro aceptado podemos devolver 409
        // sin intentar crear otra relación.
        if self
            .miembros
            .es_miembro_aceptado(grupo_id, usuario.id())
            .await
            .map_err(ErrorInvitarAGrupo::RepositorioMiembros)?
        {
            return Err(ErrorInvitarAGrupo::YaEsMiembro);
        }

        // Para entrar a un grupo nuevo deben ser amigos.
        let son_amigos = self
            .amistades
            .son_amigos(actor_id, usuario.id())
            .await
            .map_err(ErrorInvitarAGrupo::RepositorioAmistades)?;

        if !son_amigos {
            return Err(ErrorInvitarAGrupo::NoEsAmigo);
        }

        // Una invitación pendiente previa también puede
        // provocar YaEsMiembro en el repositorio por la
        // restricción única.
        self.miembros
            .invitar(grupo_id, usuario.id(), RolMiembro::Miembro)
            .await
            .map_err(mapear_error_invitar_miembro)?;

        Ok(InvitacionGrupoCreada {
            grupo_id: grupo_id.to_string(),

            usuario_id: usuario.id().to_string(),

            nombre_usuario: usuario.nombre_usuario().to_string(),
        })
    }
}

/// Conserva el comportamiento de seguridad:
/// no miembro y grupo inexistente son indistinguibles.
fn mapear_error_acceso(error: ErrorAccesoGrupo) -> ErrorInvitarAGrupo {
    match error {
        ErrorAccesoGrupo::NoEncontrado => ErrorInvitarAGrupo::GrupoNoEncontrado,

        ErrorAccesoGrupo::RepositorioGrupos(error) => ErrorInvitarAGrupo::RepositorioGrupos(error),

        ErrorAccesoGrupo::RepositorioMiembros(error) => {
            ErrorInvitarAGrupo::RepositorioMiembros(error)
        }
    }
}

/// Traduce el conflicto del repositorio de miembros
/// al 409 que usará posteriormente la capa HTTP.
fn mapear_error_invitar_miembro(error: ErrorRepositorioMiembros) -> ErrorInvitarAGrupo {
    match error {
        ErrorRepositorioMiembros::YaEsMiembro => ErrorInvitarAGrupo::YaEsMiembro,

        ErrorRepositorioMiembros::Interno => {
            ErrorInvitarAGrupo::RepositorioMiembros(ErrorRepositorioMiembros::Interno)
        }
    }
}
