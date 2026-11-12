use thiserror::Error;

use crate::aplicacion::puertos::{
    ErrorRepositorioGrupos, ErrorRepositorioMiembros, EstadoMiembro, Grupo, RepositorioGrupos,
    RepositorioMiembros,
};

/// Información resumida de un grupo que ya pertenece al usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrupoListado {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Invitación pendiente a un grupo.
///
/// Todavía NO significa que el usuario sea miembro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitacionGrupoListado {
    pub grupo_id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Resultado de GET /grupos.
///
/// Separamos grupos aceptados e invitaciones porque
/// una invitación todavía no concede acceso al grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListadoGrupos {
    pub grupos: Vec<GrupoListado>,
    pub invitaciones: Vec<InvitacionGrupoListado>,
}

/// Errores del caso de uso.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorListarGrupos {
    #[error(transparent)]
    RepositorioGrupos(#[from] ErrorRepositorioGrupos),

    #[error(transparent)]
    RepositorioMiembros(#[from] ErrorRepositorioMiembros),
}

/// Lista los grupos aceptados y las invitaciones
/// pendientes de un usuario autenticado.
pub struct ListarGrupos<'a, RG, RM>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
{
    grupos: &'a RG,
    miembros: &'a RM,
}

impl<'a, RG, RM> ListarGrupos<'a, RG, RM>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
{
    pub fn nuevo(grupos: &'a RG, miembros: &'a RM) -> Self {
        Self { grupos, miembros }
    }

    pub async fn ejecutar(&self, usuario_id: &str) -> Result<ListadoGrupos, ErrorListarGrupos> {
        // RepositorioGrupos ya sabe obtener únicamente
        // grupos donde el usuario es miembro aceptado.
        let grupos_aceptados = self.grupos.listar_por_miembro(usuario_id).await?;

        let grupos = grupos_aceptados
            .into_iter()
            .map(GrupoListado::from)
            .collect();

        // Las relaciones del usuario permiten encontrar
        // invitaciones que todavía están pendientes.
        let relaciones = self.miembros.listar_por_usuario(usuario_id).await?;

        let mut invitaciones = Vec::new();

        for relacion in relaciones {
            // Solo queremos invitaciones todavía pendientes.
            if relacion.estado != EstadoMiembro::Invitado {
                continue;
            }

            // Obtenemos los datos públicos del grupo.
            //
            // Una invitación necesariamente debería referenciar
            // un grupo existente. Si por consistencia de datos el
            // grupo ya no existe, simplemente no lo mostramos.
            let Some(grupo) = self.grupos.buscar_por_id(&relacion.grupo_id).await? else {
                continue;
            };

            invitaciones.push(InvitacionGrupoListado {
                grupo_id: grupo.id,
                nombre: grupo.nombre,
                descripcion: grupo.descripcion,
                moneda: grupo.moneda,
                fecha_actividad: grupo.fecha_actividad,
            });
        }

        Ok(ListadoGrupos {
            grupos,
            invitaciones,
        })
    }
}

impl From<Grupo> for GrupoListado {
    fn from(grupo: Grupo) -> Self {
        Self {
            id: grupo.id,
            nombre: grupo.nombre,
            descripcion: grupo.descripcion,
            moneda: grupo.moneda,
            fecha_actividad: grupo.fecha_actividad,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use crate::aplicacion::puertos::{
        ErrorRepositorioGrupos, ErrorRepositorioMiembros, EstadoMiembro, Grupo, Miembro,
        RepositorioGrupos, RepositorioMiembros, RolMiembro,
    };

    use super::*;

    #[derive(Default)]
    struct GruposMemoria {
        grupos: Mutex<Vec<Grupo>>,
    }

    impl GruposMemoria {
        fn con(grupos: Vec<Grupo>) -> Self {
            Self {
                grupos: Mutex::new(grupos),
            }
        }
    }

    #[async_trait]
    impl RepositorioGrupos for GruposMemoria {
        async fn crear(&self, grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos> {
            self.grupos.lock().unwrap().push(grupo.clone());

            Ok(())
        }

        async fn buscar_por_id(&self, id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos> {
            Ok(self
                .grupos
                .lock()
                .unwrap()
                .iter()
                .find(|grupo| grupo.id == id)
                .cloned())
        }

        async fn listar_por_miembro(
            &self,
            _usuario_id: &str,
        ) -> Result<Vec<Grupo>, ErrorRepositorioGrupos> {
            // Para este fake consideramos el primer grupo
            // como uno ya aceptado.
            Ok(self
                .grupos
                .lock()
                .unwrap()
                .iter()
                .filter(|grupo| grupo.id == "grupo-aceptado")
                .cloned()
                .collect())
        }
    }

    #[derive(Default)]
    struct MiembrosMemoria {
        relaciones: Mutex<Vec<Miembro>>,
    }

    impl MiembrosMemoria {
        fn con(relaciones: Vec<Miembro>) -> Self {
            Self {
                relaciones: Mutex::new(relaciones),
            }
        }
    }

    #[async_trait]
    impl RepositorioMiembros for MiembrosMemoria {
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
            grupo_id: &str,
        ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
            Ok(self
                .relaciones
                .lock()
                .unwrap()
                .iter()
                .filter(|miembro| miembro.grupo_id == grupo_id)
                .cloned()
                .collect())
        }

        async fn listar_por_usuario(
            &self,
            usuario_id: &str,
        ) -> Result<Vec<Miembro>, ErrorRepositorioMiembros> {
            Ok(self
                .relaciones
                .lock()
                .unwrap()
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
            Ok(self.relaciones.lock().unwrap().iter().any(|miembro| {
                miembro.grupo_id == grupo_id
                    && miembro.usuario_id == usuario_id
                    && miembro.estado == EstadoMiembro::Aceptado
            }))
        }
    }

    fn grupo(id: &str, nombre: &str) -> Grupo {
        Grupo {
            id: id.to_string(),
            nombre: nombre.to_string(),
            descripcion: None,
            moneda: "USD".to_string(),
            fecha_actividad: None,
            creador_id: "ana".to_string(),
            fecha_alta: "2026-11-11T10:00:00Z".to_string(),
        }
    }

    fn relacion(grupo_id: &str, usuario_id: &str, estado: EstadoMiembro) -> Miembro {
        Miembro {
            grupo_id: grupo_id.to_string(),

            usuario_id: usuario_id.to_string(),

            rol: RolMiembro::Miembro,

            estado,

            fecha_alta: "2026-11-11T10:00:00Z".to_string(),

            fecha_actualizacion: "2026-11-11T10:00:00Z".to_string(),
        }
    }

    #[tokio::test]
    async fn lista_grupos_aceptados_e_invitaciones_separados() {
        let grupos = GruposMemoria::con(vec![
            grupo("grupo-aceptado", "Viaje a Mérida"),
            grupo("grupo-invitacion", "Cena de Navidad"),
        ]);

        let miembros = MiembrosMemoria::con(vec![
            relacion("grupo-aceptado", "usuario-ana", EstadoMiembro::Aceptado),
            relacion("grupo-invitacion", "usuario-ana", EstadoMiembro::Invitado),
        ]);

        let caso = ListarGrupos::nuevo(&grupos, &miembros);

        let resultado = caso.ejecutar("usuario-ana").await.unwrap();

        assert_eq!(resultado.grupos.len(), 1);

        assert_eq!(resultado.grupos[0].nombre, "Viaje a Mérida");

        assert_eq!(resultado.invitaciones.len(), 1);

        assert_eq!(resultado.invitaciones[0].nombre, "Cena de Navidad");
    }

    #[tokio::test]
    async fn no_muestra_invitaciones_rechazadas() {
        let grupos = GruposMemoria::con(vec![grupo("grupo-rechazado", "Grupo viejo")]);

        let miembros = MiembrosMemoria::con(vec![relacion(
            "grupo-rechazado",
            "usuario-ana",
            EstadoMiembro::Rechazado,
        )]);

        let caso = ListarGrupos::nuevo(&grupos, &miembros);

        let resultado = caso.ejecutar("usuario-ana").await.unwrap();

        assert!(resultado.invitaciones.is_empty());
    }
}
