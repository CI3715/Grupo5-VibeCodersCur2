use thiserror::Error;

use crate::aplicacion::puertos::{
    ErrorRepositorioGrupos, ErrorRepositorioMiembros, Grupo, RepositorioGrupos, RepositorioMiembros,
};

/// Error interno reutilizable para comprobar acceso a un grupo.
///
/// `NoEncontrado` representa deliberadamente dos situaciones:
/// - el grupo realmente no existe;
/// - el grupo existe, pero el usuario no es miembro aceptado.
///
/// Hacia HTTP ambas terminarán en el mismo 404.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorAccesoGrupo {
    #[error("Grupo no encontrado.")]
    NoEncontrado,

    #[error(transparent)]
    RepositorioGrupos(#[from] ErrorRepositorioGrupos),

    #[error(transparent)]
    RepositorioMiembros(#[from] ErrorRepositorioMiembros),
}

/// Obtiene un grupo solamente si el usuario es miembro aceptado.
///
/// Es importante comprobar primero la membresía y no devolver
/// información sobre la existencia del grupo a un usuario ajeno.
pub async fn obtener_grupo_si_miembro<RG, RM>(
    grupos: &RG,
    miembros: &RM,
    grupo_id: &str,
    usuario_id: &str,
) -> Result<Grupo, ErrorAccesoGrupo>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
{
    let es_miembro = miembros.es_miembro_aceptado(grupo_id, usuario_id).await?;

    if !es_miembro {
        return Err(ErrorAccesoGrupo::NoEncontrado);
    }

    let grupo = grupos.buscar_por_id(grupo_id).await?;

    grupo.ok_or(ErrorAccesoGrupo::NoEncontrado)
}
