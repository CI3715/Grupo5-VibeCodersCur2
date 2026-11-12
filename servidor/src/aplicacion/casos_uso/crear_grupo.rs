use thiserror::Error;

use crate::aplicacion::puertos::{
    ErrorRepositorioGrupos, ErrorRepositorioMiembros, GeneradorIds, Grupo, Reloj,
    RepositorioGrupos, RepositorioMiembros, RolMiembro,
};

/// Datos necesarios para crear un grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudCrearGrupo {
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
}

/// Información pública devuelta después de crear el grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrupoCreado {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
    pub administrador_id: String,
    pub fecha_alta: String,
}

/// Errores del caso de uso CrearGrupo.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCrearGrupo {
    #[error("El nombre del grupo es obligatorio.")]
    NombreVacio,

    #[error("La moneda del grupo debe ser un código de 3 letras.")]
    MonedaInvalida,

    #[error(transparent)]
    RepositorioGrupos(#[from] ErrorRepositorioGrupos),

    #[error(transparent)]
    RepositorioMiembros(#[from] ErrorRepositorioMiembros),
}

impl ErrorCrearGrupo {
    /// Campo relacionado con errores de validación.
    pub fn campo(&self) -> Option<&'static str> {
        match self {
            Self::NombreVacio => Some("nombre"),
            Self::MonedaInvalida => Some("moneda"),

            Self::RepositorioGrupos(_) | Self::RepositorioMiembros(_) => None,
        }
    }
}

/// Crea un grupo y convierte al creador en
/// administrador aceptado.
pub struct CrearGrupo<'a, RG, RM, Rel, G>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    Rel: Reloj + ?Sized,
    G: GeneradorIds + ?Sized,
{
    grupos: &'a RG,
    miembros: &'a RM,
    reloj: &'a Rel,
    ids: &'a G,
}

impl<'a, RG, RM, Rel, G> CrearGrupo<'a, RG, RM, Rel, G>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    Rel: Reloj + ?Sized,
    G: GeneradorIds + ?Sized,
{
    pub fn nuevo(grupos: &'a RG, miembros: &'a RM, reloj: &'a Rel, ids: &'a G) -> Self {
        Self {
            grupos,
            miembros,
            reloj,
            ids,
        }
    }

    pub async fn ejecutar(
        &self,
        creador_id: &str,
        solicitud: SolicitudCrearGrupo,
    ) -> Result<GrupoCreado, ErrorCrearGrupo> {
        // El nombre es obligatorio.
        let nombre = solicitud.nombre.trim();

        if nombre.is_empty() {
            return Err(ErrorCrearGrupo::NombreVacio);
        }

        // La moneda se normaliza a mayúsculas.
        let moneda = solicitud.moneda.trim().to_uppercase();

        if moneda.len() != 3 || !moneda.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(ErrorCrearGrupo::MonedaInvalida);
        }

        let descripcion = limpiar_opcional(solicitud.descripcion);

        let fecha_actividad = limpiar_opcional(solicitud.fecha_actividad);

        let grupo = Grupo {
            id: self.ids.generar(),
            nombre: nombre.to_string(),
            descripcion,
            moneda,
            fecha_actividad,
            creador_id: creador_id.to_string(),
            fecha_alta: self.reloj.ahora(),
        };

        // Primero se persiste el grupo.
        self.grupos.crear(&grupo).await?;

        // El contrato actual de persistencia crea
        // relaciones inicialmente como invitaciones.
        //
        // Para el creador usamos rol Administrador.
        self.miembros
            .invitar(&grupo.id, creador_id, RolMiembro::Administrador)
            .await?;

        // El creador no necesita aceptar manualmente
        // su propio grupo. Se marca inmediatamente
        // como Aceptado.
        self.miembros.responder(&grupo.id, creador_id, true).await?;

        Ok(GrupoCreado {
            id: grupo.id,
            nombre: grupo.nombre,
            descripcion: grupo.descripcion,
            moneda: grupo.moneda,
            fecha_actividad: grupo.fecha_actividad,

            administrador_id: grupo.creador_id,

            fecha_alta: grupo.fecha_alta,
        })
    }
}

/// Convierte cadenas opcionales vacías en None.
fn limpiar_opcional(valor: Option<String>) -> Option<String> {
    valor.and_then(|texto| {
        let limpio = texto.trim();

        (!limpio.is_empty()).then(|| limpio.to_string())
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use crate::aplicacion::{
        fakes::{GeneradorIdsFalso, RelojFalso},
        puertos::{
            ErrorRepositorioGrupos, ErrorRepositorioMiembros, EstadoMiembro, Grupo, Miembro,
            RepositorioGrupos, RepositorioMiembros, RolMiembro,
        },
    };

    use super::*;

    /// Fake mínimo del repositorio de grupos.
    #[derive(Default)]
    struct GruposMemoria {
        grupos: Mutex<Vec<Grupo>>,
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
            Ok(vec![])
        }
    }

    /// Fake mínimo del repositorio de miembros.
    #[derive(Default)]
    struct MiembrosMemoria {
        miembros: Mutex<Vec<Miembro>>,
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

    #[tokio::test]
    async fn creador_queda_como_administrador_aceptado() {
        let grupos = GruposMemoria::default();

        let miembros = MiembrosMemoria::default();

        let reloj = RelojFalso::nuevo("2026-11-11T10:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec!["grupo-1".to_string()]);

        let caso = CrearGrupo::nuevo(&grupos, &miembros, &reloj, &ids);

        let resultado = caso
            .ejecutar(
                "usuario-ana",
                SolicitudCrearGrupo {
                    nombre: " Viaje a Mérida ".to_string(),

                    descripcion: Some(" Amigos ".to_string()),

                    moneda: "usd".to_string(),

                    fecha_actividad: Some("Marzo".to_string()),
                },
            )
            .await
            .unwrap();

        assert_eq!(resultado.nombre, "Viaje a Mérida");

        assert_eq!(resultado.moneda, "USD");

        assert!(
            miembros
                .es_miembro_aceptado("grupo-1", "usuario-ana",)
                .await
                .unwrap()
        );

        let miembros_guardados = miembros.listar_por_grupo("grupo-1").await.unwrap();

        assert_eq!(miembros_guardados[0].rol, RolMiembro::Administrador);
    }

    #[tokio::test]
    async fn rechaza_nombre_vacio() {
        let grupos = GruposMemoria::default();

        let miembros = MiembrosMemoria::default();

        let reloj = RelojFalso::nuevo("2026-11-11T10:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec!["grupo-1".to_string()]);

        let caso = CrearGrupo::nuevo(&grupos, &miembros, &reloj, &ids);

        let error = caso
            .ejecutar(
                "usuario-ana",
                SolicitudCrearGrupo {
                    nombre: "   ".to_string(),
                    descripcion: None,
                    moneda: "USD".to_string(),
                    fecha_actividad: None,
                },
            )
            .await
            .unwrap_err();

        assert_eq!(error, ErrorCrearGrupo::NombreVacio);

        assert_eq!(error.campo(), Some("nombre"));
    }

    #[tokio::test]
    async fn normaliza_moneda_a_mayusculas() {
        let grupos = GruposMemoria::default();

        let miembros = MiembrosMemoria::default();

        let reloj = RelojFalso::nuevo("2026-11-11T10:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec!["grupo-1".to_string()]);

        let caso = CrearGrupo::nuevo(&grupos, &miembros, &reloj, &ids);

        let resultado = caso
            .ejecutar(
                "usuario-ana",
                SolicitudCrearGrupo {
                    nombre: "Viaje".to_string(),

                    descripcion: None,

                    moneda: "usd".to_string(),

                    fecha_actividad: None,
                },
            )
            .await
            .unwrap();

        assert_eq!(resultado.moneda, "USD");
    }

    #[tokio::test]
    async fn rechaza_moneda_invalida() {
        let grupos = GruposMemoria::default();

        let miembros = MiembrosMemoria::default();

        let reloj = RelojFalso::nuevo("2026-11-11T10:00:00Z");

        let ids = GeneradorIdsFalso::nuevo(vec!["grupo-1".to_string()]);

        let caso = CrearGrupo::nuevo(&grupos, &miembros, &reloj, &ids);

        let error = caso
            .ejecutar(
                "usuario-ana",
                SolicitudCrearGrupo {
                    nombre: "Viaje".to_string(),

                    descripcion: None,

                    moneda: "US".to_string(),

                    fecha_actividad: None,
                },
            )
            .await
            .unwrap_err();

        assert_eq!(error, ErrorCrearGrupo::MonedaInvalida);
    }
}
