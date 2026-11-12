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

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use crate::aplicacion::puertos::{
        ErrorRepositorioGrupos, ErrorRepositorioMiembros, Grupo, Miembro, RepositorioGrupos,
        RepositorioMiembros, RolMiembro,
    };

    use super::*;

    /// Repositorio que contiene un grupo real.
    struct GruposConGrupo;

    #[async_trait]
    impl RepositorioGrupos for GruposConGrupo {
        async fn crear(&self, _grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos> {
            Ok(())
        }

        async fn buscar_por_id(&self, id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos> {
            if id == "grupo-1" {
                Ok(Some(Grupo {
                    id: "grupo-1".to_string(),
                    nombre: "Viaje".to_string(),
                    descripcion: None,
                    moneda: "USD".to_string(),
                    fecha_actividad: None,
                    creador_id: "usuario-ana".to_string(),
                    fecha_alta: "2026-11-11T10:00:00Z".to_string(),
                }))
            } else {
                Ok(None)
            }
        }

        async fn listar_por_miembro(
            &self,
            _usuario_id: &str,
        ) -> Result<Vec<Grupo>, ErrorRepositorioGrupos> {
            Ok(vec![])
        }
    }

    /// Repositorio que simula a un usuario que
    /// no pertenece a ningún grupo.
    struct MiembrosSinAcceso;

    #[async_trait]
    impl RepositorioMiembros for MiembrosSinAcceso {
        async fn invitar(
            &self,
            _grupo_id: &str,
            _usuario_id: &str,
            _rol: RolMiembro,
        ) -> Result<(), ErrorRepositorioMiembros> {
            Ok(())
        }

        async fn responder(
            &self,
            _grupo_id: &str,
            _usuario_id: &str,
            _aceptar: bool,
        ) -> Result<(), ErrorRepositorioMiembros> {
            Ok(())
        }

        async fn listar_por_grupo(
            &self,
            _grupo_id: &str,
        ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
            Ok(vec![])
        }

        async fn es_miembro_aceptado(
            &self,
            _grupo_id: &str,
            _usuario_id: &str,
        ) -> Result<bool, ErrorRepositorioMiembros> {
            Ok(false)
        }
    }

    #[tokio::test]
    async fn usuario_ajeno_no_descubre_grupo_existente() {
        let grupos = GruposConGrupo;

        let miembros = MiembrosSinAcceso;

        // grupo-1 SÍ existe, pero usuario-ajeno
        // no es miembro aceptado.
        let error = obtener_grupo_si_miembro(&grupos, &miembros, "grupo-1", "usuario-ajeno")
            .await
            .unwrap_err();

        assert_eq!(error, ErrorAccesoGrupo::NoEncontrado);
    }

    #[tokio::test]
    async fn grupo_inexistente_y_grupo_sin_acceso_dan_el_mismo_error() {
        let grupos = GruposConGrupo;

        let miembros = MiembrosSinAcceso;

        let error_existente =
            obtener_grupo_si_miembro(&grupos, &miembros, "grupo-1", "usuario-ajeno")
                .await
                .unwrap_err();

        let error_inexistente =
            obtener_grupo_si_miembro(&grupos, &miembros, "grupo-que-no-existe", "usuario-ajeno")
                .await
                .unwrap_err();

        assert_eq!(error_existente, ErrorAccesoGrupo::NoEncontrado);

        assert_eq!(error_inexistente, ErrorAccesoGrupo::NoEncontrado);

        // Esta igualdad es deliberada:
        // el usuario ajeno no puede inferir
        // si el grupo existe.
        assert_eq!(error_existente, error_inexistente);
    }
}
