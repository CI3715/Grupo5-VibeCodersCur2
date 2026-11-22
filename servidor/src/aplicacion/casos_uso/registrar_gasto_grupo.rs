use division::{ErrorDivision, Participante, Regla, TipoRegla, dividir};
use rust_decimal::Decimal;
use thiserror::Error;

use sha2::{Digest, Sha256};

use crate::aplicacion::{
    casos_uso::autorizacion_grupo::{ErrorAccesoGrupo, obtener_grupo_si_miembro},
    puertos::{
        ErrorRegistrarGastoIdempotente, ErrorRepositorioGastos, ErrorRepositorioGrupos,
        ErrorRepositorioMiembros, ErrorRepositorioUsuarios, GastoGrupo, GeneradorIds, ParteGasto,
        Reloj, RepositorioGastos, RepositorioGrupos, RepositorioMiembros, RepositorioUsuarios,
        ResultadoRegistrarGasto,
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

/// Resultado del registro idempotente.
///
/// `Creado` corresponde a HTTP 201.
/// `YaProcesado` corresponde a HTTP 200.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoRegistrarGastoGrupo {
    Creado(GastoGrupoRegistrado),

    YaProcesado(GastoGrupoRegistrado),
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

    #[error("La clave de idempotencia es obligatoria.")]
    ClaveIdempotenciaInvalida,

    #[error("La clave de idempotencia ya fue usada con datos distintos.")]
    ClaveConDatosDistintos,

    #[error("No se pudo registrar el gasto idempotente.")]
    RepositorioGastosIdempotente,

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

            Self::ClaveIdempotenciaInvalida => None,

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
        clave_idempotencia: &str,
        solicitud: SolicitudRegistrarGastoGrupo,
    ) -> Result<ResultadoRegistrarGastoGrupo, ErrorRegistrarGastoGrupo> {
        // La clave se genera una sola vez en la aplicación
        // y debe mantenerse idéntica en todos los reintentos.
        let clave_idempotencia = clave_idempotencia.trim();

        if clave_idempotencia.is_empty() {
            return Err(ErrorRegistrarGastoGrupo::ClaveIdempotenciaInvalida);
        }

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

        // La huella representa el contenido semántico de la operación.
        //
        // No incluimos:
        // - id generado del gasto;
        // - fecha_alta;
        // porque cambian entre reintentos.
        let huella = calcular_huella_gasto(
            grupo_id,
            concepto,
            monto,
            fecha,
            solicitud.pagador.trim(),
            &regla,
        );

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

        // Se implementó esta operación de forma
        // transaccional: gasto + partes se guardan juntos.
        let resultado_registro = self
            .gastos
            .registrar_idempotente(
                actor_id,
                clave_idempotencia,
                &huella,
                &gasto,
                &partes_persistencia,
            )
            .await;

        let resultado_registro = match resultado_registro {
            Ok(resultado) => resultado,

            Err(ErrorRegistrarGastoIdempotente::ClaveConDatosDistintos) => {
                return Err(ErrorRegistrarGastoGrupo::ClaveConDatosDistintos);
            }

            Err(_) => {
                return Err(ErrorRegistrarGastoGrupo::RepositorioGastosIdempotente);
            }
        };

        match resultado_registro {
            ResultadoRegistrarGasto::Creado => {
                Ok(ResultadoRegistrarGastoGrupo::Creado(GastoGrupoRegistrado {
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
                }))
            }

            ResultadoRegistrarGasto::YaProcesado(gasto_existente, partes_existentes) => {
                let respuesta = self
                    .convertir_gasto_existente(*gasto_existente, partes_existentes)
                    .await?;

                Ok(ResultadoRegistrarGastoGrupo::YaProcesado(respuesta))
            }
        }
    }

    /// Convierte el gasto ya procesado por Postgres
    /// al formato público del caso de uso.
    ///
    /// Esto se utiliza cuando llega otra vez la misma
    /// Idempotency-Key con la misma huella.
    async fn convertir_gasto_existente(
        &self,
        gasto: GastoGrupo,
        partes: Vec<ParteGasto>,
    ) -> Result<GastoGrupoRegistrado, ErrorRegistrarGastoGrupo> {
        let pagador = self
            .usuarios
            .buscar_por_id(&gasto.pagador_id)
            .await
            .map_err(ErrorRegistrarGastoGrupo::RepositorioUsuarios)?
            .ok_or(ErrorRegistrarGastoGrupo::RepositorioGastosIdempotente)?;

        let mut partes_publicas = Vec::with_capacity(partes.len());

        for parte in partes {
            let usuario = self
                .usuarios
                .buscar_por_id(&parte.usuario_id)
                .await
                .map_err(ErrorRegistrarGastoGrupo::RepositorioUsuarios)?
                .ok_or(ErrorRegistrarGastoGrupo::RepositorioGastosIdempotente)?;

            partes_publicas.push(ParteGastoRegistrada {
                usuario: usuario.nombre_usuario().to_string(),

                monto: parte.monto_final,

                con_residuo: parte.con_residuo,
            });
        }

        // Respuesta determinista.
        partes_publicas.sort_by(|a, b| a.usuario.cmp(&b.usuario));

        Ok(GastoGrupoRegistrado {
            id: gasto.id,
            grupo_id: gasto.grupo_id,

            concepto: gasto.concepto,

            monto: gasto.monto,

            fecha: gasto.fecha,

            pagador: pagador.nombre_usuario().to_string(),

            tipo_regla: gasto.tipo_regla,

            partes: partes_publicas,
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

/// Calcula una huella SHA-256 estable para la operación.
///
/// Dos solicitudes semánticamente iguales generan
/// exactamente la misma huella aunque:
/// - `100`, `100.0` y `100.00` representen el mismo monto;
/// - los participantes lleguen en distinto orden.
fn calcular_huella_gasto(
    grupo_id: &str,
    concepto: &str,
    monto: Decimal,
    fecha: &str,
    pagador: &str,
    regla: &Regla,
) -> String {
    let mut hasher = Sha256::new();

    agregar_a_huella(&mut hasher, grupo_id.trim());

    agregar_a_huella(&mut hasher, concepto.trim());

    agregar_a_huella(&mut hasher, &monto.normalize().to_string());

    agregar_a_huella(&mut hasher, fecha.trim());

    agregar_a_huella(&mut hasher, pagador.trim());

    agregar_a_huella(&mut hasher, tipo_regla_canonico(regla.tipo));

    // El orden en que el cliente envíe los
    // participantes no debe cambiar la huella.
    let mut participantes = regla
        .participantes
        .iter()
        .map(|participante| {
            (
                participante.usuario.trim().to_string(),
                participante
                    .valor
                    .map(|valor| valor.normalize().to_string()),
            )
        })
        .collect::<Vec<_>>();

    participantes.sort_by(|a, b| a.0.cmp(&b.0));

    for (usuario, valor) in participantes {
        agregar_a_huella(&mut hasher, &usuario);

        match valor {
            Some(valor) => {
                // Marca explícita para distinguir Some
                // de None.
                agregar_a_huella(&mut hasher, "valor");

                agregar_a_huella(&mut hasher, &valor);
            }

            None => {
                agregar_a_huella(&mut hasher, "sin_valor");
            }
        }
    }

    let digest = hasher.finalize();

    // Evitamos otra dependencia solo para hex.
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Añade un valor con prefijo de longitud.
///
/// Así evitamos colisiones ambiguas como:
/// ["ab", "c"] vs ["a", "bc"].
fn agregar_a_huella(hasher: &mut Sha256, valor: &str) {
    let longitud = valor.len() as u64;

    hasher.update(longitud.to_be_bytes());

    hasher.update(valor.as_bytes());
}

fn tipo_regla_canonico(tipo: TipoRegla) -> &'static str {
    match tipo {
        TipoRegla::Iguales => "iguales",

        TipoRegla::Porcentajes => "porcentajes",

        TipoRegla::Montos => "montos",
    }
}

#[cfg(test)]
mod tests_huella {
    use division::{Participante, Regla, TipoRegla};
    use rust_decimal::Decimal;

    use super::*;

    /// La representación decimal no debe cambiar
    /// la identidad de la operación.
    ///
    /// 100.00 y 100.000 representan exactamente
    /// el mismo monto.
    #[test]
    fn huella_normaliza_decimales_equivalentes() {
        let regla = Regla {
            tipo: TipoRegla::Iguales,

            participantes: vec![
                Participante {
                    usuario: "ana".to_string(),
                    valor: None,
                },
                Participante {
                    usuario: "beto".to_string(),
                    valor: None,
                },
            ],
        };

        let huella_1 = calcular_huella_gasto(
            "grupo-1",
            "Hotel",
            Decimal::new(10_000, 2),
            "2026-11-22",
            "ana",
            &regla,
        );

        let huella_2 = calcular_huella_gasto(
            "grupo-1",
            "Hotel",
            Decimal::new(100_000, 3),
            "2026-11-22",
            "ana",
            &regla,
        );

        assert_eq!(
            huella_1, huella_2,
            "montos decimales equivalentes deben producir la misma huella"
        );
    }

    /// El orden en que el cliente envía los
    /// participantes no debe cambiar la huella.
    #[test]
    fn huella_no_depende_del_orden_de_participantes() {
        let regla_1 = Regla {
            tipo: TipoRegla::Iguales,

            participantes: vec![
                Participante {
                    usuario: "ana".to_string(),
                    valor: None,
                },
                Participante {
                    usuario: "beto".to_string(),
                    valor: None,
                },
            ],
        };

        let regla_2 = Regla {
            tipo: TipoRegla::Iguales,

            participantes: vec![
                Participante {
                    usuario: "beto".to_string(),
                    valor: None,
                },
                Participante {
                    usuario: "ana".to_string(),
                    valor: None,
                },
            ],
        };

        let huella_1 = calcular_huella_gasto(
            "grupo-1",
            "Hotel",
            Decimal::new(10_000, 2),
            "2026-11-22",
            "ana",
            &regla_1,
        );

        let huella_2 = calcular_huella_gasto(
            "grupo-1",
            "Hotel",
            Decimal::new(10_000, 2),
            "2026-11-22",
            "ana",
            &regla_2,
        );

        assert_eq!(
            huella_1, huella_2,
            "el orden de los participantes no debe cambiar la huella"
        );
    }
}
