use thiserror::Error;

use crate::aplicacion::puertos::{ErrorRepositorioMiembros, EstadoMiembro, RepositorioMiembros};

/// Solicitud para responder una invitación de grupo.
///
/// `aceptar = true`  -> Aceptado
/// `aceptar = false` -> Rechazado
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolicitudResponderInvitacionGrupo {
    pub aceptar: bool,
}

/// Resultado después de responder correctamente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitacionGrupoRespondida {
    pub grupo_id: String,
    pub usuario_id: String,
    pub aceptada: bool,
}

/// Errores propios del caso de uso.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorResponderInvitacionGrupo {
    #[error("Invitación de grupo no encontrada.")]
    InvitacionNoEncontrada,

    #[error("La invitación al grupo ya fue respondida.")]
    InvitacionYaRespondida,

    #[error(transparent)]
    Repositorio(#[from] ErrorRepositorioMiembros),
}

/// Permite al usuario autenticado responder SU propia
/// invitación a un grupo.
///
/// No recibe otro usuario como parámetro: el usuario_id
/// siempre viene de la sesión autenticada.
pub struct ResponderInvitacionGrupo<'a, RM>
where
    RM: RepositorioMiembros + ?Sized,
{
    miembros: &'a RM,
}

impl<'a, RM> ResponderInvitacionGrupo<'a, RM>
where
    RM: RepositorioMiembros + ?Sized,
{
    pub fn nuevo(miembros: &'a RM) -> Self {
        Self { miembros }
    }

    pub async fn ejecutar(
        &self,
        usuario_id: &str,
        grupo_id: &str,
        solicitud: SolicitudResponderInvitacionGrupo,
    ) -> Result<InvitacionGrupoRespondida, ErrorResponderInvitacionGrupo> {
        // Buscamos las relaciones del grupo y localizamos
        // únicamente la correspondiente al usuario autenticado.
        //
        // Así otro usuario no puede responder una invitación
        // que pertenece a alguien distinto.
        let relaciones = self.miembros.listar_por_grupo(grupo_id).await?;

        let relacion = relaciones
            .into_iter()
            .find(|miembro| miembro.usuario_id == usuario_id)
            .ok_or(ErrorResponderInvitacionGrupo::InvitacionNoEncontrada)?;

        // Solo una invitación Pendiente/Invitado puede
        // responderse.
        //
        // Aceptado y Rechazado ya son estados finales
        // para esta entrega.
        if relacion.estado != EstadoMiembro::Invitado {
            return Err(ErrorResponderInvitacionGrupo::InvitacionYaRespondida);
        }

        // El repositorio realiza la actualización persistente.
        self.miembros
            .responder(grupo_id, usuario_id, solicitud.aceptar)
            .await?;

        Ok(InvitacionGrupoRespondida {
            grupo_id: grupo_id.to_string(),

            usuario_id: usuario_id.to_string(),

            aceptada: solicitud.aceptar,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use crate::aplicacion::puertos::{
        ErrorRepositorioMiembros, EstadoMiembro, Miembro, RepositorioMiembros, RolMiembro,
    };

    use super::*;

    /// Fake mínimo para probar respuestas de invitaciones
    /// sin depender de Postgres.
    #[derive(Default)]
    struct MiembrosMemoria {
        miembros: Mutex<Vec<Miembro>>,
    }

    impl MiembrosMemoria {
        fn con(miembros: Vec<Miembro>) -> Self {
            Self {
                miembros: Mutex::new(miembros),
            }
        }
    }

    #[async_trait]
    impl RepositorioMiembros for MiembrosMemoria {
        async fn invitar(
            &self,
            grupo_id: &str,
            usuario_id: &str,
            rol: RolMiembro,
        ) -> Result<(), ErrorRepositorioMiembros> {
            self.miembros.lock().unwrap().push(Miembro {
                grupo_id: grupo_id.to_string(),

                usuario_id: usuario_id.to_string(),

                rol,

                estado: EstadoMiembro::Invitado,

                fecha_alta: "2026-11-11T10:00:00Z".to_string(),

                fecha_actualizacion: "2026-11-11T10:00:00Z".to_string(),
            });

            Ok(())
        }

        async fn responder(
            &self,
            grupo_id: &str,
            usuario_id: &str,
            aceptar: bool,
        ) -> Result<(), ErrorRepositorioMiembros> {
            let mut miembros = self.miembros.lock().unwrap();

            let miembro = miembros
                .iter_mut()
                .find(|miembro| miembro.grupo_id == grupo_id && miembro.usuario_id == usuario_id)
                .ok_or(ErrorRepositorioMiembros::Interno)?;

            miembro.estado = if aceptar {
                EstadoMiembro::Aceptado
            } else {
                EstadoMiembro::Rechazado
            };

            Ok(())
        }

        async fn listar_por_grupo(
            &self,
            grupo_id: &str,
        ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
            Ok(self
                .miembros
                .lock()
                .unwrap()
                .iter()
                .filter(|miembro| miembro.grupo_id == grupo_id)
                .cloned()
                .collect())
        }

        async fn es_miembro_aceptado(
            &self,
            grupo_id: &str,
            usuario_id: &str,
        ) -> Result<bool, ErrorRepositorioMiembros> {
            Ok(self.miembros.lock().unwrap().iter().any(|miembro| {
                miembro.grupo_id == grupo_id
                    && miembro.usuario_id == usuario_id
                    && miembro.estado == EstadoMiembro::Aceptado
            }))
        }
    }

    fn miembro(usuario_id: &str, estado: EstadoMiembro) -> Miembro {
        Miembro {
            grupo_id: "grupo-1".to_string(),

            usuario_id: usuario_id.to_string(),

            rol: RolMiembro::Miembro,

            estado,

            fecha_alta: "2026-11-11T10:00:00Z".to_string(),

            fecha_actualizacion: "2026-11-11T10:00:00Z".to_string(),
        }
    }

    #[tokio::test]
    async fn invitado_puede_aceptar() {
        let miembros = MiembrosMemoria::con(vec![miembro("usuario-beto", EstadoMiembro::Invitado)]);

        let caso = ResponderInvitacionGrupo::nuevo(&miembros);

        let resultado = caso
            .ejecutar(
                "usuario-beto",
                "grupo-1",
                SolicitudResponderInvitacionGrupo { aceptar: true },
            )
            .await
            .unwrap();

        assert!(resultado.aceptada);

        assert!(
            miembros
                .es_miembro_aceptado("grupo-1", "usuario-beto",)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn invitado_puede_rechazar() {
        let miembros = MiembrosMemoria::con(vec![miembro("usuario-beto", EstadoMiembro::Invitado)]);

        let caso = ResponderInvitacionGrupo::nuevo(&miembros);

        let resultado = caso
            .ejecutar(
                "usuario-beto",
                "grupo-1",
                SolicitudResponderInvitacionGrupo { aceptar: false },
            )
            .await
            .unwrap();

        assert!(!resultado.aceptada);

        assert!(
            !miembros
                .es_miembro_aceptado("grupo-1", "usuario-beto",)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn otro_usuario_no_puede_responder_la_invitacion() {
        let miembros = MiembrosMemoria::con(vec![miembro("usuario-beto", EstadoMiembro::Invitado)]);

        let caso = ResponderInvitacionGrupo::nuevo(&miembros);

        let error = caso
            .ejecutar(
                "usuario-carla",
                "grupo-1",
                SolicitudResponderInvitacionGrupo { aceptar: true },
            )
            .await
            .unwrap_err();

        assert_eq!(error, ErrorResponderInvitacionGrupo::InvitacionNoEncontrada);
    }

    #[tokio::test]
    async fn invitacion_aceptada_no_se_responde_otra_vez() {
        let miembros = MiembrosMemoria::con(vec![miembro("usuario-beto", EstadoMiembro::Aceptado)]);

        let caso = ResponderInvitacionGrupo::nuevo(&miembros);

        let error = caso
            .ejecutar(
                "usuario-beto",
                "grupo-1",
                SolicitudResponderInvitacionGrupo { aceptar: false },
            )
            .await
            .unwrap_err();

        assert_eq!(error, ErrorResponderInvitacionGrupo::InvitacionYaRespondida);
    }

    #[tokio::test]
    async fn invitacion_rechazada_no_se_responde_otra_vez() {
        let miembros =
            MiembrosMemoria::con(vec![miembro("usuario-beto", EstadoMiembro::Rechazado)]);

        let caso = ResponderInvitacionGrupo::nuevo(&miembros);

        let error = caso
            .ejecutar(
                "usuario-beto",
                "grupo-1",
                SolicitudResponderInvitacionGrupo { aceptar: true },
            )
            .await
            .unwrap_err();

        assert_eq!(error, ErrorResponderInvitacionGrupo::InvitacionYaRespondida);
    }
}
