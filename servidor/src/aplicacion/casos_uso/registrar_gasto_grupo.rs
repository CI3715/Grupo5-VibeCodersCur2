use division::{ErrorDivision, Participante, Regla, TipoRegla, dividir};
use rust_decimal::Decimal;
use thiserror::Error;

use crate::aplicacion::{
    casos_uso::autorizacion_grupo::{ErrorAccesoGrupo, obtener_grupo_si_miembro},
    puertos::{
        ErrorRepositorioGastos, ErrorRepositorioGrupos, ErrorRepositorioMiembros,
        ErrorRepositorioUsuarios, GastoGrupo, GeneradorIds, ParteGasto, Reloj, RepositorioGastos,
        RepositorioGrupos, RepositorioMiembros, RepositorioUsuarios,
    },
};

/// Participante recibido desde la solicitud HTTP.
///
/// `valor`:
/// - None para partes iguales;
/// - porcentaje para Porcentajes;
/// - monto fijo para Montos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudParticipanteGasto {
    pub usuario: String,
    pub valor: Option<String>,
}

/// Regla solicitada para dividir el gasto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudReglaGasto {
    pub tipo: TipoRegla,
    pub participantes: Vec<SolicitudParticipanteGasto>,
}

/// Datos necesarios para registrar un gasto compartido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudRegistrarGastoGrupo {
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub pagador: String,
    pub regla: SolicitudReglaGasto,
}

/// Parte definitiva que devuelve el servidor.
///
/// Este es el resultado de `division::dividir`,
/// no una división enviada por el cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParteGastoRegistrada {
    pub usuario: String,
    pub monto: Decimal,
    pub con_residuo: bool,
}

/// Resultado público del gasto registrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoGrupoRegistrado {
    pub id: String,
    pub grupo_id: String,
    pub concepto: String,
    pub monto: Decimal,
    pub fecha: String,
    pub pagador: String,
    pub tipo_regla: TipoRegla,
    pub partes: Vec<ParteGastoRegistrada>,
}

/// Errores del caso de uso.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorRegistrarGastoGrupo {
    /// También representa deliberadamente que el actor
    /// no pertenece al grupo.
    #[error("Grupo no encontrado.")]
    GrupoNoEncontrado,

    #[error("El concepto del gasto es obligatorio.")]
    ConceptoVacio,

    #[error("La fecha del gasto es obligatoria.")]
    FechaVacia,

    #[error("El monto no es válido.")]
    MontoInvalido,

    #[error("El pagador debe ser un miembro del grupo.")]
    PagadorInvalido,

    #[error("Todos los participantes deben ser miembros del grupo.")]
    ParticipanteInvalido,

    /// Conservamos directamente el error producido por
    /// el crate compartido para mantener código, campo
    /// y mensaje exactos.
    #[error(transparent)]
    Division(#[from] ErrorDivision),

    #[error(transparent)]
    RepositorioUsuarios(ErrorRepositorioUsuarios),

    #[error(transparent)]
    RepositorioGrupos(ErrorRepositorioGrupos),

    #[error(transparent)]
    RepositorioMiembros(ErrorRepositorioMiembros),

    #[error(transparent)]
    RepositorioGastos(ErrorRepositorioGastos),
}

impl ErrorRegistrarGastoGrupo {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::ConceptoVacio => Some("concepto"),

            Self::FechaVacia => Some("fecha"),

            Self::MontoInvalido => Some("monto"),

            Self::PagadorInvalido => Some("pagador"),

            Self::ParticipanteInvalido => Some("regla"),

            Self::Division(error) => Some(error.campo()),

            _ => None,
        }
    }
}

/// Registra un gasto compartido.
///
/// El servidor:
/// 1. autoriza al actor;
/// 2. valida datos básicos;
/// 3. recalcula la división;
/// 4. comprueba pagador y participantes;
/// 5. persiste gasto + partes.
pub struct RegistrarGastoGrupo<'a, RG, RM, RU, RGA, Rel, G>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
    RGA: RepositorioGastos + ?Sized,
    Rel: Reloj + ?Sized,
    G: GeneradorIds + ?Sized,
{
    grupos: &'a RG,
    miembros: &'a RM,
    usuarios: &'a RU,
    gastos: &'a RGA,
    reloj: &'a Rel,
    ids: &'a G,
}

impl<'a, RG, RM, RU, RGA, Rel, G> RegistrarGastoGrupo<'a, RG, RM, RU, RGA, Rel, G>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
    RGA: RepositorioGastos + ?Sized,
    Rel: Reloj + ?Sized,
    G: GeneradorIds + ?Sized,
{
    pub fn nuevo(
        grupos: &'a RG,
        miembros: &'a RM,
        usuarios: &'a RU,
        gastos: &'a RGA,
        reloj: &'a Rel,
        ids: &'a G,
    ) -> Self {
        Self {
            grupos,
            miembros,
            usuarios,
            gastos,
            reloj,
            ids,
        }
    }

    pub async fn ejecutar(
        &self,
        actor_id: &str,
        grupo_id: &str,
        solicitud: SolicitudRegistrarGastoGrupo,
    ) -> Result<GastoGrupoRegistrado, ErrorRegistrarGastoGrupo> {
        // La primera regla es de seguridad.
        //
        // Un usuario ajeno recibe el mismo resultado
        // que si el grupo no existiera.
        obtener_grupo_si_miembro(self.grupos, self.miembros, grupo_id, actor_id)
            .await
            .map_err(mapear_error_acceso)?;

        let concepto = solicitud.concepto.trim();

        if concepto.is_empty() {
            return Err(ErrorRegistrarGastoGrupo::ConceptoVacio);
        }

        let fecha = solicitud.fecha.trim();

        if fecha.is_empty() {
            return Err(ErrorRegistrarGastoGrupo::FechaVacia);
        }

        // Se parsea como Decimal exacto.
        // Nunca usamos f32 ni f64.
        let monto = solicitud
            .monto
            .trim()
            .parse::<Decimal>()
            .map_err(|_| ErrorRegistrarGastoGrupo::MontoInvalido)?;

        // Convertimos el contrato recibido al contrato
        // del crate compartido `division`.
        let participantes = solicitud
            .regla
            .participantes
            .iter()
            .map(|participante| {
                let valor = participante
                    .valor
                    .as_ref()
                    .map(|valor| {
                        valor
                            .trim()
                            .parse::<Decimal>()
                            .map_err(|_| ErrorRegistrarGastoGrupo::ParticipanteInvalido)
                    })
                    .transpose()?;

                Ok(Participante {
                    usuario: participante.usuario.clone(),

                    valor,
                })
            })
            .collect::<Result<Vec<_>, ErrorRegistrarGastoGrupo>>()?;

        let regla = Regla {
            tipo: solicitud.regla.tipo,
            participantes,
        };

        // AQUÍ ocurre la división definitiva.
        //
        // El resultado guardado siempre es este,
        // independientemente de lo mostrado previamente
        // en la app.
        let partes = dividir(monto, &regla)?;

        // El pagador se busca por nombre exacto.
        let pagador = self
            .usuarios
            .buscar_por_nombre_usuario(&solicitud.pagador)
            .await
            .map_err(ErrorRegistrarGastoGrupo::RepositorioUsuarios)?
            .ok_or(ErrorRegistrarGastoGrupo::PagadorInvalido)?;

        // Quien pagó tiene que ser miembro aceptado.
        if !self
            .miembros
            .es_miembro_aceptado(grupo_id, pagador.id())
            .await
            .map_err(ErrorRegistrarGastoGrupo::RepositorioMiembros)?
        {
            return Err(ErrorRegistrarGastoGrupo::PagadorInvalido);
        }

        // Convertimos las partes calculadas por nombre
        // de usuario a los IDs que necesita Postgres.
        let mut partes_persistencia = Vec::with_capacity(partes.len());

        for parte in &partes {
            let usuario = self
                .usuarios
                .buscar_por_nombre_usuario(&parte.usuario)
                .await
                .map_err(ErrorRegistrarGastoGrupo::RepositorioUsuarios)?
                .ok_or(ErrorRegistrarGastoGrupo::ParticipanteInvalido)?;

            // Todos los participantes tienen que ser
            // miembros aceptados del grupo.
            if !self
                .miembros
                .es_miembro_aceptado(grupo_id, usuario.id())
                .await
                .map_err(ErrorRegistrarGastoGrupo::RepositorioMiembros)?
            {
                return Err(ErrorRegistrarGastoGrupo::ParticipanteInvalido);
            }

            // Conservamos el valor introducido originalmente
            // porque Seijas lo persiste junto a la parte.
            let valor_indicado = regla
                .participantes
                .iter()
                .find(|participante| participante.usuario == parte.usuario)
                .and_then(|participante| participante.valor);

            partes_persistencia.push(ParteGasto {
                usuario_id: usuario.id().to_string(),

                valor_indicado,

                monto_final: parte.monto,

                con_residuo: parte.con_residuo,
            });
        }

        let gasto_id = self.ids.generar();

        let gasto = GastoGrupo {
            id: gasto_id.clone(),
            grupo_id: grupo_id.to_string(),

            // Quien registra el gasto puede ser distinto
            // de quien realmente pagó.
            autor_id: actor_id.to_string(),

            concepto: concepto.to_string(),

            monto,

            fecha: fecha.to_string(),

            pagador_id: pagador.id().to_string(),

            tipo_regla: regla.tipo,

            fecha_alta: self.reloj.ahora(),
        };

        // Seijas implementó esta operación de forma
        // transaccional: gasto + partes se guardan juntos.
        self.gastos
            .registrar(&gasto, &partes_persistencia)
            .await
            .map_err(ErrorRegistrarGastoGrupo::RepositorioGastos)?;

        Ok(GastoGrupoRegistrado {
            id: gasto_id,
            grupo_id: grupo_id.to_string(),

            concepto: concepto.to_string(),

            monto,
            fecha: fecha.to_string(),

            pagador: solicitud.pagador,

            tipo_regla: regla.tipo,

            partes: partes
                .into_iter()
                .map(|parte| ParteGastoRegistrada {
                    usuario: parte.usuario,

                    monto: parte.monto,

                    con_residuo: parte.con_residuo,
                })
                .collect(),
        })
    }
}

fn mapear_error_acceso(error: ErrorAccesoGrupo) -> ErrorRegistrarGastoGrupo {
    match error {
        ErrorAccesoGrupo::NoEncontrado => ErrorRegistrarGastoGrupo::GrupoNoEncontrado,

        ErrorAccesoGrupo::RepositorioGrupos(error) => {
            ErrorRegistrarGastoGrupo::RepositorioGrupos(error)
        }

        ErrorAccesoGrupo::RepositorioMiembros(error) => {
            ErrorRegistrarGastoGrupo::RepositorioMiembros(error)
        }
    }
}
