use thiserror::Error;

use crate::{
    aplicacion::puertos::{
        Amistad, ErrorRepositorioAmistades, ErrorRepositorioUsuarios, EstadoAmistad, GeneradorIds,
        Reloj, RepositorioAmistades, RepositorioUsuarios,
    },
    dominio::Usuario,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsuarioEncontrado {
    pub nombre_usuario: String,
    pub nombre_visible: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelacionAmistad {
    pub id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub fecha_alta: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListadoAmistades {
    pub amigos: Vec<RelacionAmistad>,
    pub enviadas: Vec<RelacionAmistad>,
    pub recibidas: Vec<RelacionAmistad>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitacionAmistadCreada {
    pub amistad_id: String,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub fecha_alta: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitacionAmistadRespondida {
    pub amistad_id: String,
    pub estado: EstadoAmistad,
    pub fecha_actualizacion: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorBuscarUsuario {
    #[error("El nombre de usuario es obligatorio.")]
    NombreUsuarioVacio,
    #[error("Usuario no encontrado.")]
    UsuarioNoEncontrado,
    #[error(transparent)]
    Repositorio(#[from] ErrorRepositorioUsuarios),
}

pub struct BuscarUsuario<'a, RU: ?Sized> {
    usuarios: &'a RU,
}

impl<'a, RU: RepositorioUsuarios + ?Sized> BuscarUsuario<'a, RU> {
    pub fn nuevo(usuarios: &'a RU) -> Self {
        Self { usuarios }
    }

    pub async fn ejecutar(
        &self,
        nombre_usuario: &str,
    ) -> Result<UsuarioEncontrado, ErrorBuscarUsuario> {
        if nombre_usuario.is_empty() {
            return Err(ErrorBuscarUsuario::NombreUsuarioVacio);
        }

        let usuario = self
            .usuarios
            .buscar_por_nombre_usuario(nombre_usuario)
            .await?
            .ok_or(ErrorBuscarUsuario::UsuarioNoEncontrado)?;

        Ok(UsuarioEncontrado {
            nombre_usuario: usuario.nombre_usuario().to_string(),
            nombre_visible: usuario.nombre_visible().to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorInvitarAmistad {
    #[error("No puedes enviarte una invitación a ti mismo.")]
    AutoInvitacion,
    #[error("Usuario no encontrado.")]
    UsuarioNoEncontrado,
    #[error("Ya existe una invitación pendiente entre estos usuarios.")]
    InvitacionPendienteDuplicada,
    #[error("Ya son amigos.")]
    YaSonAmigos,
    #[error(transparent)]
    RepositorioUsuarios(#[from] ErrorRepositorioUsuarios),
    #[error(transparent)]
    RepositorioAmistades(#[from] ErrorRepositorioAmistades),
}

pub struct InvitarAmistad<'a, RA: ?Sized, RU: ?Sized, GI: ?Sized, R: ?Sized> {
    amistades: &'a RA,
    usuarios: &'a RU,
    generador_ids: &'a GI,
    reloj: &'a R,
}

impl<'a, RA, RU, GI, R> InvitarAmistad<'a, RA, RU, GI, R>
where
    RA: RepositorioAmistades + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
    GI: GeneradorIds + ?Sized,
    R: Reloj + ?Sized,
{
    pub fn nuevo(amistades: &'a RA, usuarios: &'a RU, generador_ids: &'a GI, reloj: &'a R) -> Self {
        Self {
            amistades,
            usuarios,
            generador_ids,
            reloj,
        }
    }

    pub async fn ejecutar(
        &self,
        emisor_id: &str,
        nombre_usuario: &str,
    ) -> Result<InvitacionAmistadCreada, ErrorInvitarAmistad> {
        let usuario = self
            .usuarios
            .buscar_por_nombre_usuario(nombre_usuario)
            .await?
            .ok_or(ErrorInvitarAmistad::UsuarioNoEncontrado)?;

        if usuario.id() == emisor_id {
            return Err(ErrorInvitarAmistad::AutoInvitacion);
        }

        if self.amistades.son_amigos(emisor_id, usuario.id()).await? {
            return Err(ErrorInvitarAmistad::YaSonAmigos);
        }

        let ahora = self.reloj.ahora();
        let amistad = Amistad {
            id: self.generador_ids.generar(),
            emisor_id: emisor_id.to_string(),
            destinatario_id: usuario.id().to_string(),
            estado: EstadoAmistad::Pendiente,
            fecha_alta: ahora.clone(),
            fecha_actualizacion: ahora,
        };

        self.amistades
            .crear(&amistad)
            .await
            .map_err(|error| match error {
                ErrorRepositorioAmistades::InvitacionPendienteDuplicada => {
                    ErrorInvitarAmistad::InvitacionPendienteDuplicada
                }
                ErrorRepositorioAmistades::YaSonAmigos => ErrorInvitarAmistad::YaSonAmigos,
                error => ErrorInvitarAmistad::RepositorioAmistades(error),
            })?;

        Ok(InvitacionAmistadCreada {
            amistad_id: amistad.id,
            nombre_usuario: usuario.nombre_usuario().to_string(),
            nombre_visible: usuario.nombre_visible().to_string(),
            fecha_alta: amistad.fecha_alta,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SolicitudResponderInvitacionAmistad {
    pub aceptar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorResponderInvitacionAmistad {
    #[error("Invitación de amistad no encontrada.")]
    InvitacionNoEncontrada,
    #[error("Solo el destinatario puede responder esta invitación.")]
    NoDestinatario,
    #[error("La invitación ya fue respondida.")]
    InvitacionYaRespondida,
    #[error(transparent)]
    Repositorio(#[from] ErrorRepositorioAmistades),
}

pub struct ResponderInvitacionAmistad<'a, RA: ?Sized, R: ?Sized> {
    amistades: &'a RA,
    reloj: &'a R,
}

impl<'a, RA, R> ResponderInvitacionAmistad<'a, RA, R>
where
    RA: RepositorioAmistades + ?Sized,
    R: Reloj + ?Sized,
{
    pub fn nuevo(amistades: &'a RA, reloj: &'a R) -> Self {
        Self { amistades, reloj }
    }

    pub async fn ejecutar(
        &self,
        usuario_id: &str,
        amistad_id: &str,
        solicitud: SolicitudResponderInvitacionAmistad,
    ) -> Result<InvitacionAmistadRespondida, ErrorResponderInvitacionAmistad> {
        let amistad = self
            .amistades
            .buscar_por_id(amistad_id)
            .await?
            .ok_or(ErrorResponderInvitacionAmistad::InvitacionNoEncontrada)?;

        if amistad.destinatario_id != usuario_id {
            return Err(ErrorResponderInvitacionAmistad::NoDestinatario);
        }

        if amistad.estado != EstadoAmistad::Pendiente {
            return Err(ErrorResponderInvitacionAmistad::InvitacionYaRespondida);
        }

        let estado = if solicitud.aceptar {
            EstadoAmistad::Aceptada
        } else {
            EstadoAmistad::Rechazada
        };
        let fecha_actualizacion = self.reloj.ahora();

        let actualizada = self
            .amistades
            .actualizar_estado(amistad_id, EstadoAmistad::Pendiente, estado)
            .await?;
        if !actualizada {
            return Err(ErrorResponderInvitacionAmistad::InvitacionYaRespondida);
        }

        Ok(InvitacionAmistadRespondida {
            amistad_id: amistad_id.to_string(),
            estado,
            fecha_actualizacion,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorListarAmistades {
    #[error(transparent)]
    RepositorioAmistades(#[from] ErrorRepositorioAmistades),
    #[error(transparent)]
    RepositorioUsuarios(#[from] ErrorRepositorioUsuarios),
}

pub struct ListarAmistades<'a, RA: ?Sized, RU: ?Sized> {
    amistades: &'a RA,
    usuarios: &'a RU,
}

impl<'a, RA, RU> ListarAmistades<'a, RA, RU>
where
    RA: RepositorioAmistades + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
{
    pub fn nuevo(amistades: &'a RA, usuarios: &'a RU) -> Self {
        Self {
            amistades,
            usuarios,
        }
    }

    pub async fn ejecutar(
        &self,
        usuario_id: &str,
    ) -> Result<ListadoAmistades, ErrorListarAmistades> {
        let relaciones = self.amistades.listar_por_usuario(usuario_id).await?;
        let mut listado = ListadoAmistades::default();

        for amistad in relaciones {
            let destino_id = if amistad.emisor_id == usuario_id {
                &amistad.destinatario_id
            } else {
                &amistad.emisor_id
            };
            if matches!(
                amistad.estado,
                EstadoAmistad::Rechazada | EstadoAmistad::Eliminada
            ) {
                continue;
            }

            let usuario = self
                .usuarios
                .buscar_por_id(destino_id)
                .await?
                .ok_or(ErrorRepositorioUsuarios::Interno)?;
            let relacion = relacion_publica(&amistad, &usuario);

            match amistad.estado {
                EstadoAmistad::Aceptada => listado.amigos.push(relacion),
                EstadoAmistad::Pendiente if amistad.emisor_id == usuario_id => {
                    listado.enviadas.push(relacion)
                }
                EstadoAmistad::Pendiente => listado.recibidas.push(relacion),
                EstadoAmistad::Rechazada | EstadoAmistad::Eliminada => {}
            }
        }

        Ok(listado)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorEliminarAmistad {
    #[error("Amistad no encontrada.")]
    AmistadNoEncontrada,
    #[error(transparent)]
    Repositorio(#[from] ErrorRepositorioAmistades),
}

pub struct EliminarAmistad<'a, RA: ?Sized> {
    amistades: &'a RA,
}

impl<'a, RA: RepositorioAmistades + ?Sized> EliminarAmistad<'a, RA> {
    pub fn nuevo(amistades: &'a RA) -> Self {
        Self { amistades }
    }

    pub async fn ejecutar(
        &self,
        usuario_id: &str,
        amistad_id: &str,
    ) -> Result<(), ErrorEliminarAmistad> {
        let amistad = self
            .amistades
            .buscar_por_id(amistad_id)
            .await?
            .ok_or(ErrorEliminarAmistad::AmistadNoEncontrada)?;
        if amistad.estado != EstadoAmistad::Aceptada
            || (amistad.emisor_id != usuario_id && amistad.destinatario_id != usuario_id)
        {
            return Err(ErrorEliminarAmistad::AmistadNoEncontrada);
        }

        let actualizada = self
            .amistades
            .actualizar_estado(
                amistad_id,
                EstadoAmistad::Aceptada,
                EstadoAmistad::Eliminada,
            )
            .await?;
        if !actualizada {
            return Err(ErrorEliminarAmistad::AmistadNoEncontrada);
        }

        Ok(())
    }
}

fn relacion_publica(amistad: &Amistad, usuario: &Usuario) -> RelacionAmistad {
    RelacionAmistad {
        id: amistad.id.clone(),
        nombre_usuario: usuario.nombre_usuario().to_string(),
        nombre_visible: usuario.nombre_visible().to_string(),
        fecha_alta: amistad.fecha_alta.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aplicacion::{
        fakes::{
            GeneradorIdsFalso, RelojFalso, RepositorioAmistadesFalso, RepositorioUsuariosMemoria,
        },
        puertos::RepositorioUsuarios,
    };

    async fn agregar_usuario(usuarios: &RepositorioUsuariosMemoria, id: &str, username: &str) {
        usuarios
            .guardar(
                &Usuario::nuevo(
                    id.to_string(),
                    username.to_string(),
                    format!("Visible {username}"),
                    format!("{username}@example.com"),
                    "hash".to_string(),
                    "2026-11-12T12:00:00Z".to_string(),
                )
                .unwrap(),
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn busqueda_es_exacta_y_no_devuelve_correo() {
        let usuarios = RepositorioUsuariosMemoria::nuevo();
        agregar_usuario(&usuarios, "u1", "ana").await;

        let caso = BuscarUsuario::nuevo(&usuarios);
        assert_eq!(
            caso.ejecutar("ana").await.unwrap(),
            UsuarioEncontrado {
                nombre_usuario: "ana".to_string(),
                nombre_visible: "Visible ana".to_string(),
            }
        );
        assert_eq!(
            caso.ejecutar("an").await.unwrap_err(),
            ErrorBuscarUsuario::UsuarioNoEncontrado
        );
    }

    #[tokio::test]
    async fn invitacion_rechaza_auto_invitacion_y_duplicados_en_cualquier_sentido() {
        let usuarios = RepositorioUsuariosMemoria::nuevo();
        agregar_usuario(&usuarios, "u1", "ana").await;
        agregar_usuario(&usuarios, "u2", "beto").await;
        let amistades = RepositorioAmistadesFalso::nuevo();
        let ids = GeneradorIdsFalso::nuevo(vec!["amistad-1".to_string(), "amistad-2".to_string()]);
        let reloj = RelojFalso::nuevo("2026-11-12T12:00:00Z");
        let caso = InvitarAmistad::nuevo(&amistades, &usuarios, &ids, &reloj);

        assert_eq!(
            caso.ejecutar("u1", "ana").await.unwrap_err(),
            ErrorInvitarAmistad::AutoInvitacion
        );
        caso.ejecutar("u1", "beto").await.unwrap();
        let listado_ana = ListarAmistades::nuevo(&amistades, &usuarios)
            .ejecutar("u1")
            .await
            .unwrap();
        let listado_beto = ListarAmistades::nuevo(&amistades, &usuarios)
            .ejecutar("u2")
            .await
            .unwrap();
        assert_eq!(listado_ana.enviadas.len(), 1);
        assert_eq!(listado_beto.recibidas.len(), 1);
        assert_eq!(
            caso.ejecutar("u2", "ana").await.unwrap_err(),
            ErrorInvitarAmistad::InvitacionPendienteDuplicada
        );
    }

    #[tokio::test]
    async fn invitacion_rechaza_a_usuarios_que_ya_son_amigos() {
        let usuarios = RepositorioUsuariosMemoria::nuevo();
        agregar_usuario(&usuarios, "u1", "ana").await;
        agregar_usuario(&usuarios, "u2", "beto").await;
        let amistades = RepositorioAmistadesFalso::nuevo();
        let ids = GeneradorIdsFalso::nuevo(vec!["amistad-1".to_string(), "amistad-2".to_string()]);
        let reloj = RelojFalso::nuevo("2026-11-12T12:00:00Z");
        let invitar = InvitarAmistad::nuevo(&amistades, &usuarios, &ids, &reloj);
        invitar.ejecutar("u1", "beto").await.unwrap();
        ResponderInvitacionAmistad::nuevo(&amistades, &reloj)
            .ejecutar(
                "u2",
                "amistad-1",
                SolicitudResponderInvitacionAmistad { aceptar: true },
            )
            .await
            .unwrap();

        assert_eq!(
            invitar.ejecutar("u2", "ana").await.unwrap_err(),
            ErrorInvitarAmistad::YaSonAmigos
        );
    }

    #[tokio::test]
    async fn responder_solo_destinatario_y_una_vez_listar_y_eliminar() {
        let usuarios = RepositorioUsuariosMemoria::nuevo();
        agregar_usuario(&usuarios, "u1", "ana").await;
        agregar_usuario(&usuarios, "u2", "beto").await;
        let amistades = RepositorioAmistadesFalso::nuevo();
        let ids = GeneradorIdsFalso::nuevo(vec!["amistad-1".to_string()]);
        let reloj = RelojFalso::nuevo("2026-11-12T12:00:00Z");
        InvitarAmistad::nuevo(&amistades, &usuarios, &ids, &reloj)
            .ejecutar("u1", "beto")
            .await
            .unwrap();

        let responder = ResponderInvitacionAmistad::nuevo(&amistades, &reloj);
        assert_eq!(
            responder
                .ejecutar(
                    "u1",
                    "amistad-1",
                    SolicitudResponderInvitacionAmistad { aceptar: true }
                )
                .await
                .unwrap_err(),
            ErrorResponderInvitacionAmistad::NoDestinatario
        );
        responder
            .ejecutar(
                "u2",
                "amistad-1",
                SolicitudResponderInvitacionAmistad { aceptar: true },
            )
            .await
            .unwrap();
        assert_eq!(
            responder
                .ejecutar(
                    "u2",
                    "amistad-1",
                    SolicitudResponderInvitacionAmistad { aceptar: false }
                )
                .await
                .unwrap_err(),
            ErrorResponderInvitacionAmistad::InvitacionYaRespondida
        );

        let listado = ListarAmistades::nuevo(&amistades, &usuarios)
            .ejecutar("u1")
            .await
            .unwrap();
        assert_eq!(listado.amigos.len(), 1);
        assert!(listado.enviadas.is_empty());
        assert!(listado.recibidas.is_empty());

        EliminarAmistad::nuevo(&amistades)
            .ejecutar("u1", "amistad-1")
            .await
            .unwrap();
        assert_eq!(
            EliminarAmistad::nuevo(&amistades)
                .ejecutar("u2", "amistad-1")
                .await
                .unwrap_err(),
            ErrorEliminarAmistad::AmistadNoEncontrada
        );
    }
}
