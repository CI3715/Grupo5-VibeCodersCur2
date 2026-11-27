use std::collections::HashSet;

use thiserror::Error;

use crate::puertos::{
    AlmacenEventos, AlmacenSincronizacionLibro, CifradorLibro, ErrorCifradoLibro,
    ErrorFormatoLibro, ErrorTransporteSincronizacion, EventoRechazado, FormatoLibro, GeneradorIds,
    LoteSincronizacion, Reloj, TransporteSincronizacion,
};

/// Cantidad máxima de intentos cuando Git informa que el remoto cambió.
///
/// Un `RemotoCambio` obliga a volver al paso de traer/fusionar antes
/// de intentar publicar nuevamente.
const MAX_INTENTOS_PUBLICACION: usize = 3;

/// Resultado visible de una sincronización exitosa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoSincronizacionLibro {
    /// Eventos locales que se publicaron en esta sincronización.
    pub enviados: u32,

    /// Eventos nuevos recibidos desde otros dispositivos.
    pub recibidos: u32,

    /// Eventos remotos rechazados porque su id ya existía localmente
    /// con otro contenido.
    pub rechazados: Vec<EventoRechazado>,

    /// Momento RFC 3339 de la sincronización exitosa.
    pub ultima_sincronizacion: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorSincronizarLibro {
    #[error("No se pudo acceder al estado local del libro.")]
    Almacen,

    #[error(transparent)]
    Transporte(#[from] ErrorTransporteSincronizacion),

    #[error(transparent)]
    Cifrado(#[from] ErrorCifradoLibro),

    #[error(transparent)]
    Formato(#[from] ErrorFormatoLibro),

    #[error("Ocurrió un error interno durante la sincronización.")]
    Interno,
}

/// Sincroniza el libro personal con otros dispositivos.
///
/// El caso de uso no conoce SQLite, Git, carpetas, JSONL ni los detalles
/// criptográficos. Todas esas responsabilidades están detrás de puertos.
pub struct SincronizarLibro<'a, A, T, C, F, R, G> {
    almacen: &'a mut A,
    transporte: &'a mut T,
    cifrador: &'a C,
    formato: &'a F,
    reloj: &'a R,
    generador_ids: &'a G,
    dispositivo: &'a str,
    frase: &'a str,
}

impl<'a, A, T, C, F, R, G> SincronizarLibro<'a, A, T, C, F, R, G>
where
    A: AlmacenEventos + AlmacenSincronizacionLibro<Error = <A as AlmacenEventos>::Error>,
    T: TransporteSincronizacion,
    C: CifradorLibro,
    F: FormatoLibro,
    R: Reloj,
    G: GeneradorIds,
{
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        almacen: &'a mut A,
        transporte: &'a mut T,
        cifrador: &'a C,
        formato: &'a F,
        reloj: &'a R,
        generador_ids: &'a G,
        dispositivo: &'a str,
        frase: &'a str,
    ) -> Self {
        Self {
            almacen,
            transporte,
            cifrador,
            formato,
            reloj,
            generador_ids,
            dispositivo,
            frase,
        }
    }

    pub fn ejecutar(&mut self) -> Result<ResultadoSincronizacionLibro, ErrorSincronizarLibro> {
        let mut recibidos = 0_u32;
        let mut rechazados = Vec::new();

        // El lote saliente se prepara una sola vez.
        //
        // Si Git responde RemotoCambio, reutilizamos exactamente el mismo
        // lote después de volver a traer los cambios remotos.
        let mut lote_saliente: Option<(LoteSincronizacion, Vec<String>)> = None;

        for intento in 0..MAX_INTENTOS_PUBLICACION {
            self.recibir(&mut recibidos, &mut rechazados)?;

            if lote_saliente.is_none() {
                lote_saliente = self.preparar_lote_saliente()?;
            }

            if let Some((lote, _)) = &lote_saliente {
                self.transporte.enviar(lote)?;
            }

            match self.transporte.publicar() {
                Ok(()) => {
                    let momento = self.reloj.ahora();

                    let enviados = match &lote_saliente {
                        Some((_, ids)) => {
                            self.almacen
                                .marcar_eventos_enviados(ids, &momento)
                                .map_err(|_| ErrorSincronizarLibro::Almacen)?;

                            u32::try_from(ids.len()).map_err(|_| ErrorSincronizarLibro::Interno)?
                        }
                        None => 0,
                    };

                    self.almacen
                        .marcar_sincronizado(&momento)
                        .map_err(|_| ErrorSincronizarLibro::Almacen)?;

                    return Ok(ResultadoSincronizacionLibro {
                        enviados,
                        recibidos,
                        rechazados,
                        ultima_sincronizacion: momento,
                    });
                }

                Err(ErrorTransporteSincronizacion::RemotoCambio)
                    if intento + 1 < MAX_INTENTOS_PUBLICACION =>
                {
                    // Volvemos al comienzo:
                    // traer -> fusionar -> enviar -> publicar.
                }

                Err(error) => {
                    return Err(ErrorSincronizarLibro::Transporte(error));
                }
            }
        }

        Err(ErrorSincronizarLibro::Transporte(
            ErrorTransporteSincronizacion::RemotoCambio,
        ))
    }

    /// Paso 1 y 2:
    ///
    /// traer lotes remotos todavía no procesados, descifrarlos,
    /// validar completamente su formato y fusionarlos.
    fn recibir(
        &mut self,
        recibidos: &mut u32,
        rechazados: &mut Vec<EventoRechazado>,
    ) -> Result<(), ErrorSincronizarLibro> {
        let lotes_ya_leidos = self
            .almacen
            .lotes_ya_leidos()
            .map_err(|_| ErrorSincronizarLibro::Almacen)?;

        let lotes = self.transporte.traer(&lotes_ya_leidos)?;

        for lote in lotes {
            // Primero se autentica y descifra TODO el lote.
            let claro = self.cifrador.descifrar(&lote.contenido, self.frase)?;

            // Después se valida TODO el formato.
            //
            // Solamente si ambos pasos funcionan se modifica el libro.
            let eventos = self.formato.deserializar(&claro)?;

            let informe = self
                .almacen
                .importar_eventos(eventos)
                .map_err(|_| ErrorSincronizarLibro::Almacen)?;

            *recibidos = recibidos
                .checked_add(informe.nuevos)
                .ok_or(ErrorSincronizarLibro::Interno)?;

            rechazados.extend(informe.rechazados);

            // Un lote se marca como leído únicamente después de haber sido
            // descifrado, validado y fusionado correctamente.
            let momento = self.reloj.ahora();

            self.almacen
                .marcar_lote_leido(&lote.id, &momento)
                .map_err(|_| ErrorSincronizarLibro::Almacen)?;
        }

        Ok(())
    }

    /// Paso 3:
    ///
    /// prepara un lote solamente con eventos creados en ESTE dispositivo
    /// que todavía no han sido publicados.
    fn preparar_lote_saliente(
        &self,
    ) -> Result<Option<(LoteSincronizacion, Vec<String>)>, ErrorSincronizarLibro> {
        let ya_enviados = self
            .almacen
            .eventos_ya_enviados()
            .map_err(|_| ErrorSincronizarLibro::Almacen)?;

        let ya_enviados = ya_enviados.into_iter().collect::<HashSet<_>>();

        let eventos = self
            .almacen
            .listar()
            .map_err(|_| ErrorSincronizarLibro::Almacen)?;

        let pendientes = eventos
            .into_iter()
            .filter(|evento| {
                evento.dispositivo_origen == self.dispositivo && !ya_enviados.contains(&evento.id)
            })
            .collect::<Vec<_>>();

        if pendientes.is_empty() {
            return Ok(None);
        }

        let momento = self.reloj.ahora();

        let claro = self.formato.serializar(&pendientes, &momento)?;

        let contenido = self.cifrador.cifrar(&claro, self.frase)?;

        let ids = pendientes
            .iter()
            .map(|evento| evento.id.clone())
            .collect::<Vec<_>>();

        let lote = LoteSincronizacion {
            id: self.generador_ids.generar(),
            dispositivo_origen: self.dispositivo.to_string(),
            contenido,
        };

        Ok(Some((lote, ids)))
    }
}
