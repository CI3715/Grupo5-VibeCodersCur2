use division::{GastoDividido, Parte, TipoRegla, calcular_balances};
use rust_decimal::Decimal;
use thiserror::Error;

use crate::aplicacion::{
    casos_uso::autorizacion_grupo::{ErrorAccesoGrupo, obtener_grupo_si_miembro},
    puertos::{
        ErrorRepositorioGastos, ErrorRepositorioGrupos, ErrorRepositorioMiembros,
        ErrorRepositorioUsuarios, EstadoMiembro, RepositorioGastos, RepositorioGrupos,
        RepositorioMiembros, RepositorioUsuarios, RolMiembro,
    },
};

/// Miembro aceptado mostrado dentro del grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MiembroGrupoVisto {
    pub usuario: String,
    pub rol: RolMiembro,
}

/// Parte de un gasto mostrada al cliente.
///
/// Internamente Postgres trabaja con usuario_id,
/// pero hacia la API mostramos el nombre de usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParteGastoVista {
    pub usuario: String,
    pub monto: Decimal,
    pub con_residuo: bool,
}

/// Gasto completo mostrado dentro del grupo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GastoGrupoVisto {
    pub id: String,
    pub concepto: String,
    pub monto: Decimal,
    pub fecha: String,
    pub pagador: String,
    pub tipo_regla: TipoRegla,
    pub partes: Vec<ParteGastoVista>,
}

/// Balance final de un miembro.
///
/// Positivo: le deben.
/// Negativo: debe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceGrupoVisto {
    pub usuario: String,
    pub balance: Decimal,
}

/// Vista completa devuelta por GET /grupos/{id}.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrupoVisto {
    pub id: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub moneda: String,
    pub fecha_actividad: Option<String>,
    pub miembros: Vec<MiembroGrupoVisto>,
    pub gastos: Vec<GastoGrupoVisto>,
    pub balances: Vec<BalanceGrupoVisto>,
}

/// Errores del caso de uso.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorVerGrupo {
    /// También representa que el usuario autenticado
    /// no pertenece al grupo.
    #[error("Grupo no encontrado.")]
    GrupoNoEncontrado,

    /// Representa inconsistencias internas entre tablas,
    /// por ejemplo una parte que apunta a un usuario inexistente.
    #[error("Los datos almacenados del grupo son inconsistentes.")]
    DatosInconsistentes,

    #[error(transparent)]
    RepositorioUsuarios(ErrorRepositorioUsuarios),

    #[error(transparent)]
    RepositorioGrupos(ErrorRepositorioGrupos),

    #[error(transparent)]
    RepositorioMiembros(ErrorRepositorioMiembros),

    #[error(transparent)]
    RepositorioGastos(ErrorRepositorioGastos),
}

/// Reconstruye la vista completa de un grupo.
///
/// Importante:
/// la autorización se comprueba antes de devolver
/// cualquier información sobre el grupo.
pub struct VerGrupo<'a, RG, RM, RGA, RU>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    RGA: RepositorioGastos + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
{
    grupos: &'a RG,
    miembros: &'a RM,
    gastos: &'a RGA,
    usuarios: &'a RU,
}

impl<'a, RG, RM, RGA, RU> VerGrupo<'a, RG, RM, RGA, RU>
where
    RG: RepositorioGrupos + ?Sized,
    RM: RepositorioMiembros + ?Sized,
    RGA: RepositorioGastos + ?Sized,
    RU: RepositorioUsuarios + ?Sized,
{
    pub fn nuevo(grupos: &'a RG, miembros: &'a RM, gastos: &'a RGA, usuarios: &'a RU) -> Self {
        Self {
            grupos,
            miembros,
            gastos,
            usuarios,
        }
    }

    pub async fn ejecutar(
        &self,
        actor_id: &str,
        grupo_id: &str,
    ) -> Result<GrupoVisto, ErrorVerGrupo> {
        // Esta comprobación oculta deliberadamente
        // la existencia del grupo a un usuario ajeno.
        let grupo = obtener_grupo_si_miembro(self.grupos, self.miembros, grupo_id, actor_id)
            .await
            .map_err(mapear_error_acceso)?;

        // -------------------------------------------------
        // Miembros aceptados
        // -------------------------------------------------

        let relaciones = self
            .miembros
            .listar_por_grupo(grupo_id)
            .await
            .map_err(ErrorVerGrupo::RepositorioMiembros)?;

        let mut miembros_vista = Vec::new();

        let mut nombres_miembros = Vec::new();

        for relacion in relaciones {
            // Invitado y Rechazado no son miembros.
            if relacion.estado != EstadoMiembro::Aceptado {
                continue;
            }

            let usuario = self
                .usuarios
                .buscar_por_id(&relacion.usuario_id)
                .await
                .map_err(ErrorVerGrupo::RepositorioUsuarios)?
                .ok_or(ErrorVerGrupo::DatosInconsistentes)?;

            let nombre_usuario = usuario.nombre_usuario().to_string();

            nombres_miembros.push(nombre_usuario.clone());

            miembros_vista.push(MiembroGrupoVisto {
                usuario: nombre_usuario,
                rol: relacion.rol,
            });
        }

        // Orden estable para que la respuesta sea
        // determinista.
        miembros_vista.sort_by(|a, b| a.usuario.cmp(&b.usuario));

        nombres_miembros.sort();

        // -------------------------------------------------
        // Gastos + partes
        // -------------------------------------------------

        let gastos_guardados = self
            .gastos
            .listar_por_grupo(grupo_id)
            .await
            .map_err(ErrorVerGrupo::RepositorioGastos)?;

        let mut gastos_vista = Vec::new();

        // Esta estructura es exactamente la que espera
        // division::calcular_balances().
        let mut gastos_divididos = Vec::new();

        for gasto in gastos_guardados {
            // listar_por_grupo devuelve los gastos,
            // mientras buscar_por_id recupera también
            // las partes persistidas.
            let (_, partes_guardadas) = self
                .gastos
                .buscar_por_id(&gasto.id)
                .await
                .map_err(ErrorVerGrupo::RepositorioGastos)?
                .ok_or(ErrorVerGrupo::DatosInconsistentes)?;

            // Convertimos pagador_id al nombre de usuario.
            let pagador = self
                .usuarios
                .buscar_por_id(&gasto.pagador_id)
                .await
                .map_err(ErrorVerGrupo::RepositorioUsuarios)?
                .ok_or(ErrorVerGrupo::DatosInconsistentes)?;

            let nombre_pagador = pagador.nombre_usuario().to_string();

            let mut partes_vista = Vec::new();

            let mut partes_division = Vec::new();

            for parte in partes_guardadas {
                let usuario = self
                    .usuarios
                    .buscar_por_id(&parte.usuario_id)
                    .await
                    .map_err(ErrorVerGrupo::RepositorioUsuarios)?
                    .ok_or(ErrorVerGrupo::DatosInconsistentes)?;

                let nombre = usuario.nombre_usuario().to_string();

                // Versión utilizada por la respuesta HTTP.
                partes_vista.push(ParteGastoVista {
                    usuario: nombre.clone(),

                    monto: parte.monto_final,

                    con_residuo: parte.con_residuo,
                });

                // Versión utilizada por el crate division.
                partes_division.push(Parte {
                    usuario: nombre,
                    monto: parte.monto_final,
                    con_residuo: parte.con_residuo,
                });
            }

            partes_vista.sort_by(|a, b| a.usuario.cmp(&b.usuario));

            partes_division.sort_by(|a, b| a.usuario.cmp(&b.usuario));

            // Datos que necesita calcular_balances().
            gastos_divididos.push(GastoDividido {
                pagador: nombre_pagador.clone(),

                monto: gasto.monto,

                partes: partes_division,
            });

            gastos_vista.push(GastoGrupoVisto {
                id: gasto.id,
                concepto: gasto.concepto,

                monto: gasto.monto,

                fecha: gasto.fecha,

                pagador: nombre_pagador,

                tipo_regla: gasto.tipo_regla,

                partes: partes_vista,
            });
        }

        // -------------------------------------------------
        // Balances exactos
        // -------------------------------------------------

        let balances = calcular_balances(&nombres_miembros, &gastos_divididos)
            .into_iter()
            .map(|balance| BalanceGrupoVisto {
                usuario: balance.usuario,

                balance: balance.balance,
            })
            .collect();

        Ok(GrupoVisto {
            id: grupo.id,
            nombre: grupo.nombre,
            descripcion: grupo.descripcion,
            moneda: grupo.moneda,
            fecha_actividad: grupo.fecha_actividad,
            miembros: miembros_vista,
            gastos: gastos_vista,
            balances,
        })
    }
}

/// Mantiene la regla de seguridad:
/// grupo inexistente y usuario ajeno producen el mismo error.
fn mapear_error_acceso(error: ErrorAccesoGrupo) -> ErrorVerGrupo {
    match error {
        ErrorAccesoGrupo::NoEncontrado => ErrorVerGrupo::GrupoNoEncontrado,

        ErrorAccesoGrupo::RepositorioGrupos(error) => ErrorVerGrupo::RepositorioGrupos(error),

        ErrorAccesoGrupo::RepositorioMiembros(error) => ErrorVerGrupo::RepositorioMiembros(error),
    }
}

#[cfg(test)]
mod tests {
    use division::{GastoDividido, Parte, calcular_balances};
    use rust_decimal::Decimal;

    #[test]
    fn balances_reconstruidos_suman_exactamente_cero() {
        let miembros = vec!["ana".to_string(), "beto".to_string(), "carla".to_string()];

        let gastos = vec![GastoDividido {
            pagador: "ana".to_string(),

            monto: Decimal::new(10_000, 2),

            partes: vec![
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
        }];

        let balances = calcular_balances(&miembros, &gastos);

        let suma: Decimal = balances.iter().map(|balance| balance.balance).sum();

        assert_eq!(suma, Decimal::ZERO);

        assert_eq!(balances[0].balance.to_string(), "66.66");

        assert_eq!(balances[1].balance.to_string(), "-33.33");

        assert_eq!(balances[2].balance.to_string(), "-33.33");
    }
}
