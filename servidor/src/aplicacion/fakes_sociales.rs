use std::sync::Mutex;

use async_trait::async_trait;

use crate::dominio::{EstadoMiembroGrupo, GastoGrupo, Grupo, MiembroGrupo};

use super::puertos::{
    ErrorRepositorioGastos, ErrorRepositorioGrupos, ErrorRepositorioMiembros, RepositorioGastos,
    RepositorioGrupos, RepositorioMiembros,
};

/// Repositorio de grupos completamente en memoria.
///
/// Permite probar los casos de uso sociales sin Postgres.
#[derive(Debug, Default)]
pub struct RepositorioGruposMemoria {
    grupos: Mutex<Vec<Grupo>>,
}

impl RepositorioGruposMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Ayuda para inspeccionar el contenido durante pruebas.
    pub fn grupos(&self) -> Vec<Grupo> {
        self.grupos
            .lock()
            .expect("el mutex del repositorio de grupos fue envenenado")
            .clone()
    }
}

#[async_trait]
impl RepositorioGrupos for RepositorioGruposMemoria {
    async fn crear(&self, grupo: &Grupo) -> Result<(), ErrorRepositorioGrupos> {
        let mut grupos = self
            .grupos
            .lock()
            .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        if grupos.iter().any(|existente| existente.id() == grupo.id()) {
            return Err(ErrorRepositorioGrupos::GrupoDuplicado);
        }

        grupos.push(grupo.clone());

        Ok(())
    }

    async fn buscar_por_id(&self, grupo_id: &str) -> Result<Option<Grupo>, ErrorRepositorioGrupos> {
        let grupos = self
            .grupos
            .lock()
            .map_err(|_| ErrorRepositorioGrupos::Interno)?;

        Ok(grupos.iter().find(|grupo| grupo.id() == grupo_id).cloned())
    }
}

/// Repositorio de miembros e invitaciones en memoria.
#[derive(Debug, Default)]
pub struct RepositorioMiembrosMemoria {
    miembros: Mutex<Vec<MiembroGrupo>>,
}

impl RepositorioMiembrosMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Ayuda para pruebas.
    pub fn miembros(&self) -> Vec<MiembroGrupo> {
        self.miembros
            .lock()
            .expect("el mutex del repositorio de miembros fue envenenado")
            .clone()
    }
}

#[async_trait]
impl RepositorioMiembros for RepositorioMiembrosMemoria {
    async fn crear(&self, miembro: &MiembroGrupo) -> Result<(), ErrorRepositorioMiembros> {
        let mut miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        // Solo puede existir una relación por grupo + usuario.
        if miembros.iter().any(|existente| {
            existente.grupo_id() == miembro.grupo_id()
                && existente.usuario_id() == miembro.usuario_id()
        }) {
            return Err(ErrorRepositorioMiembros::RelacionDuplicada);
        }

        miembros.push(miembro.clone());

        Ok(())
    }

    async fn buscar(
        &self,
        grupo_id: &str,
        usuario_id: &str,
    ) -> Result<Option<MiembroGrupo>, ErrorRepositorioMiembros> {
        let miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(miembros
            .iter()
            .find(|miembro| miembro.grupo_id() == grupo_id && miembro.usuario_id() == usuario_id)
            .cloned())
    }

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<MiembroGrupo>, ErrorRepositorioMiembros> {
        let miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(miembros
            .iter()
            .filter(|miembro| miembro.grupo_id() == grupo_id)
            .cloned()
            .collect())
    }

    async fn listar_por_usuario(
        &self,
        usuario_id: &str,
    ) -> Result<Vec<MiembroGrupo>, ErrorRepositorioMiembros> {
        let miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        Ok(miembros
            .iter()
            .filter(|miembro| miembro.usuario_id() == usuario_id)
            .cloned()
            .collect())
    }

    async fn actualizar_estado(
        &self,
        grupo_id: &str,
        usuario_id: &str,
        estado: EstadoMiembroGrupo,
    ) -> Result<(), ErrorRepositorioMiembros> {
        let mut miembros = self
            .miembros
            .lock()
            .map_err(|_| ErrorRepositorioMiembros::Interno)?;

        let miembro = miembros
            .iter_mut()
            .find(|miembro| miembro.grupo_id() == grupo_id && miembro.usuario_id() == usuario_id)
            .ok_or(ErrorRepositorioMiembros::MiembroNoEncontrado)?;

        let aceptar = match estado {
            EstadoMiembroGrupo::Aceptado => true,

            EstadoMiembroGrupo::Rechazado => false,

            EstadoMiembroGrupo::Pendiente => {
                return Err(ErrorRepositorioMiembros::Interno);
            }
        };

        miembro
            .responder(aceptar)
            .map_err(|_| ErrorRepositorioMiembros::InvitacionYaRespondida)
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

        Ok(miembros
            .iter()
            .find(|miembro| miembro.grupo_id() == grupo_id && miembro.usuario_id() == usuario_id)
            .is_some_and(MiembroGrupo::esta_aceptado))
    }
}

/// Repositorio de gastos compartidos en memoria.
#[derive(Debug, Default)]
pub struct RepositorioGastosMemoria {
    gastos: Mutex<Vec<GastoGrupo>>,
}

impl RepositorioGastosMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Ayuda para pruebas.
    pub fn gastos(&self) -> Vec<GastoGrupo> {
        self.gastos
            .lock()
            .expect("el mutex del repositorio de gastos fue envenenado")
            .clone()
    }
}

#[async_trait]
impl RepositorioGastos for RepositorioGastosMemoria {
    async fn crear(&self, gasto: &GastoGrupo) -> Result<(), ErrorRepositorioGastos> {
        let mut gastos = self
            .gastos
            .lock()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        if gastos.iter().any(|existente| existente.id() == gasto.id()) {
            return Err(ErrorRepositorioGastos::GastoDuplicado);
        }

        gastos.push(gasto.clone());

        Ok(())
    }

    async fn listar_por_grupo(
        &self,
        grupo_id: &str,
    ) -> Result<Vec<GastoGrupo>, ErrorRepositorioGastos> {
        let gastos = self
            .gastos
            .lock()
            .map_err(|_| ErrorRepositorioGastos::Interno)?;

        Ok(gastos
            .iter()
            .filter(|gasto| gasto.grupo_id() == grupo_id)
            .cloned()
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use division::{Parte, TipoRegla};

    use rust_decimal::Decimal;

    use super::*;

    fn grupo() -> Grupo {
        Grupo::nuevo(
            "grupo-1".to_string(),
            "Viaje".to_string(),
            None,
            "USD".to_string(),
            Some("Mérida".to_string()),
            "u-ana".to_string(),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn repositorio_guarda_y_busca_grupo() {
        let repositorio = RepositorioGruposMemoria::nuevo();

        repositorio.crear(&grupo()).await.unwrap();

        let encontrado = repositorio.buscar_por_id("grupo-1").await.unwrap().unwrap();

        assert_eq!(encontrado.nombre(), "Viaje");
    }

    #[tokio::test]
    async fn invitado_pendiente_no_es_miembro_aceptado() {
        let repositorio = RepositorioMiembrosMemoria::nuevo();

        let invitacion = MiembroGrupo::invitacion(
            "grupo-1".to_string(),
            "u-beto".to_string(),
            "beto".to_string(),
        );

        repositorio.crear(&invitacion).await.unwrap();

        assert!(
            !repositorio
                .es_miembro_aceptado("grupo-1", "u-beto",)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn invitado_aceptado_si_es_miembro() {
        let repositorio = RepositorioMiembrosMemoria::nuevo();

        repositorio
            .crear(&MiembroGrupo::invitacion(
                "grupo-1".to_string(),
                "u-beto".to_string(),
                "beto".to_string(),
            ))
            .await
            .unwrap();

        repositorio
            .actualizar_estado("grupo-1", "u-beto", EstadoMiembroGrupo::Aceptado)
            .await
            .unwrap();

        assert!(
            repositorio
                .es_miembro_aceptado("grupo-1", "u-beto",)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn no_permite_dos_relaciones_del_mismo_usuario_con_grupo() {
        let repositorio = RepositorioMiembrosMemoria::nuevo();

        let invitacion = MiembroGrupo::invitacion(
            "grupo-1".to_string(),
            "u-beto".to_string(),
            "beto".to_string(),
        );

        repositorio.crear(&invitacion).await.unwrap();

        let error = repositorio.crear(&invitacion).await.unwrap_err();

        assert_eq!(error, ErrorRepositorioMiembros::RelacionDuplicada);
    }

    #[tokio::test]
    async fn guarda_y_lista_gastos_del_grupo() {
        let repositorio = RepositorioGastosMemoria::nuevo();

        let gasto = GastoGrupo::nuevo(
            "gasto-1".to_string(),
            "grupo-1".to_string(),
            "Cena".to_string(),
            Decimal::new(10_000, 2),
            "2026-11-11".to_string(),
            "ana".to_string(),
            TipoRegla::Iguales,
            vec![
                Parte {
                    usuario: "ana".to_string(),
                    monto: Decimal::new(3334, 2),
                    con_residuo: true,
                },
                Parte {
                    usuario: "beto".to_string(),
                    monto: Decimal::new(3333, 2),
                    con_residuo: false,
                },
                Parte {
                    usuario: "carla".to_string(),
                    monto: Decimal::new(3333, 2),
                    con_residuo: false,
                },
            ],
        )
        .unwrap();

        repositorio.crear(&gasto).await.unwrap();

        let gastos = repositorio.listar_por_grupo("grupo-1").await.unwrap();

        assert_eq!(gastos.len(), 1);

        assert_eq!(gastos[0].partes()[0].usuario, "ana");

        assert!(gastos[0].partes()[0].con_residuo);
    }
}
