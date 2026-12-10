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
        let mut lote_saliente_registrado = false;

        for intento in 0..MAX_INTENTOS_PUBLICACION {
            self.recibir(&mut recibidos, &mut rechazados)?;

            if lote_saliente.is_none() {
                lote_saliente = self.preparar_lote_saliente()?;
            }

            if let Some((lote, ids)) = &lote_saliente {
                self.transporte.enviar(lote)?;

                // Desde este momento el lote ya quedó persistido por el transporte:
                //
                // - Git: archivo local + índice;
                // - carpeta: archivo definitivo;
                // - memoria: lote guardado en el destino falso.
                //
                // Por eso no debemos generar otro lote con estos mismos eventos
                // aunque la publicación posterior falle o la aplicación se cierre.
                if !lote_saliente_registrado {
                    let momento = self.reloj.ahora();

                    self.almacen
                        .marcar_eventos_enviados(ids, &momento)
                        .map_err(|_| ErrorSincronizarLibro::Almacen)?;

                    lote_saliente_registrado = true;
                }
            }

            match self.transporte.publicar() {
                Ok(()) => {
                    let momento = self.reloj.ahora();

                    let enviados = match &lote_saliente {
                        Some((_, ids)) => {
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
            let ids_del_lote = eventos
                .iter()
                .map(|evento| evento.id.clone())
                .collect::<Vec<_>>();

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

            // Sus eventos ya están en el destino: no hay que volver a
            // publicarlos desde este dispositivo.
            self.almacen
                .marcar_eventos_enviados(&ids_del_lote, &momento)
                .map_err(|_| ErrorSincronizarLibro::Almacen)?;

            self.almacen
                .marcar_lote_leido(&lote.id, &momento)
                .map_err(|_| ErrorSincronizarLibro::Almacen)?;
        }

        Ok(())
    }

    /// Paso 3:
    ///
    /// prepara un lote con los eventos del libro que todavía no están en el
    /// destino: los creados aquí y también los que entraron por importar un
    /// respaldo. Los que llegaron desde el destino ya quedaron marcados al
    /// recibirlos, así que no se reenvían.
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
            .filter(|evento| !ya_enviados.contains(&evento.id))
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;
    use crate::fakes::{
        AlmacenEventosMemoria, CifradorLibroFalso, DestinoSincronizacionMemoria, GeneradorIdsFalso,
        RelojFalso, TransporteSincronizacionMemoria,
    };
    use crate::puertos::{DatosEvento, EventoLibro};
    use dominio::libro::{CuentaCreada, MovimientoRegistrado, TipoCuenta, TipoMovimiento};

    use crate::casos_uso::ListarCuentas;

    const FRASE: &str = "una frase de paso larga";
    const MOMENTO: &str = "2026-11-26T12:00:00Z";

    /// Formato mínimo para estas pruebas.
    ///
    /// No prueba JSONL: eso corresponde al adaptador de formato.
    /// Aquí solamente queremos comprobar la orquestación de SincronizarLibro.
    #[derive(Default)]
    struct FormatoLibroFalso {
        estado: RefCell<EstadoFormato>,
    }

    #[derive(Default)]
    struct EstadoFormato {
        siguiente: usize,
        lotes: HashMap<Vec<u8>, Vec<EventoLibro>>,
    }

    struct TransporteFallaAlPublicar {
        interno: TransporteSincronizacionMemoria,
    }

    impl TransporteSincronizacion for TransporteFallaAlPublicar {
        fn traer(
            &mut self,
            lotes_ya_leidos: &[String],
        ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteSincronizacion> {
            self.interno.traer(lotes_ya_leidos)
        }

        fn enviar(
            &mut self,
            lote: &LoteSincronizacion,
        ) -> Result<(), ErrorTransporteSincronizacion> {
            self.interno.enviar(lote)
        }

        fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion> {
            Err(ErrorTransporteSincronizacion::DestinoInaccesible)
        }
    }

    impl FormatoLibro for FormatoLibroFalso {
        fn serializar(
            &self,
            eventos: &[EventoLibro],
            _exportado_en: &str,
        ) -> Result<Vec<u8>, ErrorFormatoLibro> {
            let mut estado = self.estado.borrow_mut();

            let clave = format!("FORMATO-{}", estado.siguiente).into_bytes();
            estado.siguiente += 1;

            estado.lotes.insert(clave.clone(), eventos.to_vec());

            Ok(clave)
        }

        fn deserializar(&self, contenido: &[u8]) -> Result<Vec<EventoLibro>, ErrorFormatoLibro> {
            self.estado
                .borrow()
                .lotes
                .get(contenido)
                .cloned()
                .ok_or(ErrorFormatoLibro::ArchivoInvalido)
        }
    }

    fn evento(id: &str, dispositivo: &str, nombre: &str, saldo: &str) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-11-20T09:00:00Z".to_string(),
            dispositivo_origen: dispositivo.to_string(),
            datos: DatosEvento::CuentaCreada(CuentaCreada {
                cuenta_id: format!("cuenta-{id}"),
                nombre: nombre.to_string(),
                tipo: TipoCuenta::Banco,
                moneda: "USD".to_string(),
                saldo_inicial: saldo.to_string(),
            }),
        }
    }

    fn movimiento(
        id_evento: &str,
        id_movimiento: &str,
        dispositivo: &str,
        tipo: TipoMovimiento,
        monto: &str,
    ) -> EventoLibro {
        EventoLibro {
            id: id_evento.to_string(),
            momento: "2026-11-21T09:00:00Z".to_string(),
            dispositivo_origen: dispositivo.to_string(),
            datos: DatosEvento::MovimientoRegistrado(MovimientoRegistrado {
                movimiento_id: id_movimiento.to_string(),
                cuenta_id: "cuenta-evento-comun".to_string(),
                tipo,
                monto: monto.to_string(),
                fecha: "2026-11-21".to_string(),
                categoria_id: "categoria-prueba".to_string(),
                nota: None,
            }),
        }
    }

    #[test]
    fn no_reenvia_los_eventos_que_llegaron_del_destino() {
        let destino = DestinoSincronizacionMemoria::nuevo();
        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        // El teléfono publica primero su evento.
        let mut telefono = AlmacenEventosMemoria::nuevo();
        AlmacenEventos::guardar(
            &mut telefono,
            evento("evento-telefono", "telefono", "Banco teléfono", "50.00"),
        )
        .unwrap();
        let mut transporte_telefono =
            TransporteSincronizacionMemoria::nuevo("telefono", destino.clone());
        let ids_telefono = GeneradorIdsFalso::nuevo(vec!["lote-telefono".into()]);
        SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        let mut transporte = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());
        let mut almacen = AlmacenEventosMemoria::nuevo();
        AlmacenEventos::guardar(
            &mut almacen,
            evento("evento-laptop", "laptop", "Banco laptop", "100.00"),
        )
        .unwrap();
        let ids = GeneradorIdsFalso::nuevo(vec!["lote-laptop".into()]);

        let resultado = SincronizarLibro::nuevo(
            &mut almacen,
            &mut transporte,
            &cifrador,
            &formato,
            &reloj,
            &ids,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        // Recibe el del teléfono y publica solo el suyo.
        assert_eq!(resultado.enviados, 1);
        assert_eq!(resultado.recibidos, 1);
        assert!(resultado.rechazados.is_empty());
        assert_eq!(destino.cantidad_lotes(), 2);

        // Los dos quedan como "ya están en el destino".
        let enviados = AlmacenSincronizacionLibro::eventos_ya_enviados(&almacen).unwrap();
        assert_eq!(enviados.len(), 2);
        assert!(enviados.contains(&"evento-laptop".to_string()));
        assert!(enviados.contains(&"evento-telefono".to_string()));
    }

    #[test]
    fn envia_los_eventos_importados_de_un_respaldo() {
        // La laptop restauró un respaldo hecho en otro dispositivo que nunca
        // sincronizó: esos eventos tienen que llegar al teléfono.
        let destino = DestinoSincronizacionMemoria::nuevo();
        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        let mut laptop = AlmacenEventosMemoria::nuevo();
        AlmacenEventos::guardar(
            &mut laptop,
            evento("evento-respaldo", "computadora-vieja", "Banco", "100.00"),
        )
        .unwrap();
        let mut transporte_laptop =
            TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());
        let ids_laptop = GeneradorIdsFalso::nuevo(vec!["lote-laptop".into()]);
        let resultado = SincronizarLibro::nuevo(
            &mut laptop,
            &mut transporte_laptop,
            &cifrador,
            &formato,
            &reloj,
            &ids_laptop,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();
        assert_eq!(resultado.enviados, 1);

        let mut telefono = AlmacenEventosMemoria::nuevo();
        let mut transporte_telefono = TransporteSincronizacionMemoria::nuevo("telefono", destino);
        let ids_telefono = GeneradorIdsFalso::nuevo(Vec::new());
        let recibido = SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();
        assert_eq!(recibido.recibidos, 1);
        assert_eq!(recibido.enviados, 0, "no lo devuelve al destino");
        assert_eq!(
            AlmacenEventos::listar(&telefono).unwrap()[0].id,
            "evento-respaldo"
        );
    }

    #[test]
    fn dos_dispositivos_fusionan_eventos_y_repetir_es_idempotente() {
        let destino = DestinoSincronizacionMemoria::nuevo();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        let mut laptop = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(&mut laptop, evento("evento-1", "laptop", "Banco", "100.00"))
            .unwrap();

        let mut transporte_laptop =
            TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        let ids_laptop = GeneradorIdsFalso::nuevo(vec!["lote-laptop-1".into()]);

        let resultado_laptop = SincronizarLibro::nuevo(
            &mut laptop,
            &mut transporte_laptop,
            &cifrador,
            &formato,
            &reloj,
            &ids_laptop,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(resultado_laptop.enviados, 1);

        let mut telefono = AlmacenEventosMemoria::nuevo();
        let mut transporte_telefono = TransporteSincronizacionMemoria::nuevo("telefono", destino);

        // El teléfono no tiene eventos propios por enviar.
        let ids_telefono = GeneradorIdsFalso::nuevo(Vec::new());

        let primera = SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(primera.enviados, 0);
        assert_eq!(primera.recibidos, 1);
        assert!(primera.rechazados.is_empty());

        let eventos = AlmacenEventos::listar(&telefono).unwrap();

        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].id, "evento-1");

        // El lote ya quedó marcado como leído. Volver a sincronizar no
        // debe recibirlo ni enviar el evento remoto otra vez.
        let segunda = SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(segunda.enviados, 0);
        assert_eq!(segunda.recibidos, 0);
        assert!(segunda.rechazados.is_empty());

        assert_eq!(AlmacenEventos::listar(&telefono).unwrap().len(), 1);
    }

    #[test]
    fn reporta_conflicto_de_mismo_id_con_contenido_distinto() {
        let destino = DestinoSincronizacionMemoria::nuevo();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        let mut laptop = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(
            &mut laptop,
            evento("evento-1", "laptop", "Versión laptop", "100.00"),
        )
        .unwrap();

        let mut transporte_laptop =
            TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        let ids_laptop = GeneradorIdsFalso::nuevo(vec!["lote-conflicto".into()]);

        SincronizarLibro::nuevo(
            &mut laptop,
            &mut transporte_laptop,
            &cifrador,
            &formato,
            &reloj,
            &ids_laptop,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        let mut telefono = AlmacenEventosMemoria::nuevo();

        let evento_local = evento("evento-1", "telefono", "Versión teléfono", "200.00");

        AlmacenEventos::guardar(&mut telefono, evento_local.clone()).unwrap();

        // Evitamos que este test además genere un lote saliente:
        // el evento local ya se considera publicado.
        AlmacenSincronizacionLibro::marcar_eventos_enviados(
            &mut telefono,
            &["evento-1".to_string()],
            MOMENTO,
        )
        .unwrap();

        let mut transporte_telefono = TransporteSincronizacionMemoria::nuevo("telefono", destino);

        let ids_telefono = GeneradorIdsFalso::nuevo(Vec::new());

        let resultado = SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(resultado.recibidos, 0);
        assert_eq!(resultado.enviados, 0);
        assert_eq!(resultado.rechazados.len(), 1);
        assert_eq!(resultado.rechazados[0].id, "evento-1");

        // El conflicto no reemplaza el evento local.
        assert_eq!(
            AlmacenEventos::listar(&telefono).unwrap(),
            vec![evento_local]
        );
    }

    #[test]
    fn destino_inaccesible_no_marca_eventos_como_enviados_ni_sincronizados() {
        let destino = DestinoSincronizacionMemoria::nuevo();
        destino.establecer_accesible(false);

        let mut transporte = TransporteSincronizacionMemoria::nuevo("laptop", destino);

        let mut almacen = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(
            &mut almacen,
            evento("evento-1", "laptop", "Banco", "100.00"),
        )
        .unwrap();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);
        let ids = GeneradorIdsFalso::nuevo(vec!["lote-1".into()]);

        let error = SincronizarLibro::nuevo(
            &mut almacen,
            &mut transporte,
            &cifrador,
            &formato,
            &reloj,
            &ids,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap_err();

        assert_eq!(
            error,
            ErrorSincronizarLibro::Transporte(ErrorTransporteSincronizacion::DestinoInaccesible)
        );

        assert!(
            AlmacenSincronizacionLibro::eventos_ya_enviados(&almacen)
                .unwrap()
                .is_empty()
        );

        assert_eq!(
            AlmacenSincronizacionLibro::ultima_sincronizacion(&almacen).unwrap(),
            None
        );

        // El evento sigue estando en el libro.
        assert_eq!(AlmacenEventos::listar(&almacen).unwrap().len(), 1);
    }

    struct TransporteConRemotoCambio {
        interno: TransporteSincronizacionMemoria,
        cambios_pendientes: usize,
        intentos_publicacion: usize,
    }

    impl TransporteSincronizacion for TransporteConRemotoCambio {
        fn traer(
            &mut self,
            lotes_ya_leidos: &[String],
        ) -> Result<Vec<LoteSincronizacion>, ErrorTransporteSincronizacion> {
            self.interno.traer(lotes_ya_leidos)
        }

        fn enviar(
            &mut self,
            lote: &LoteSincronizacion,
        ) -> Result<(), ErrorTransporteSincronizacion> {
            self.interno.enviar(lote)
        }

        fn publicar(&mut self) -> Result<(), ErrorTransporteSincronizacion> {
            self.intentos_publicacion += 1;

            if self.cambios_pendientes > 0 {
                self.cambios_pendientes -= 1;
                return Err(ErrorTransporteSincronizacion::RemotoCambio);
            }

            self.interno.publicar()
        }
    }

    #[test]
    fn remoto_cambio_vuelve_a_traer_y_reintenta_el_mismo_lote() {
        let destino = DestinoSincronizacionMemoria::nuevo();

        let interno = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        let mut transporte = TransporteConRemotoCambio {
            interno,
            cambios_pendientes: 1,
            intentos_publicacion: 0,
        };

        let mut almacen = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(
            &mut almacen,
            evento("evento-1", "laptop", "Banco", "100.00"),
        )
        .unwrap();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        // Debe consumirse un único id aunque haya dos intentos de publicación:
        // el caso de uso reutiliza el mismo lote.
        let ids = GeneradorIdsFalso::nuevo(vec!["lote-reutilizado".into()]);

        let resultado = SincronizarLibro::nuevo(
            &mut almacen,
            &mut transporte,
            &cifrador,
            &formato,
            &reloj,
            &ids,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(resultado.enviados, 1);
        assert_eq!(resultado.recibidos, 0);

        assert_eq!(transporte.intentos_publicacion, 2);

        // Reenviar el mismo lote es idempotente; no aparecen dos lotes.
        assert_eq!(destino.cantidad_lotes(), 1);
    }

    #[test]
    fn dos_dispositivos_convergen_en_eventos_y_saldo() {
        let destino = DestinoSincronizacionMemoria::nuevo();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        // Ambos dispositivos parten del mismo libro:
        // una cuenta USD con saldo inicial 100.00.
        let cuenta = evento("evento-comun", "origen", "Cuenta común", "100.00");

        // Luego trabajan sin conexión.
        //
        // Laptop registra un ingreso de 100.00.
        let ingreso_laptop = movimiento(
            "evento-laptop",
            "movimiento-laptop",
            "laptop",
            TipoMovimiento::Ingreso,
            "100.00",
        );

        // Teléfono registra un gasto de 33.33.
        let gasto_telefono = movimiento(
            "evento-telefono",
            "movimiento-telefono",
            "telefono",
            TipoMovimiento::Gasto,
            "33.33",
        );

        // Saldo esperado después de converger:
        //
        // 100.00 + 100.00 - 33.33 = 166.67
        let mut laptop = AlmacenEventosMemoria::nuevo();
        let mut telefono = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(&mut laptop, cuenta.clone()).unwrap();

        AlmacenEventos::guardar(&mut telefono, cuenta.clone()).unwrap();

        AlmacenEventos::guardar(&mut laptop, ingreso_laptop.clone()).unwrap();

        AlmacenEventos::guardar(&mut telefono, gasto_telefono.clone()).unwrap();

        let mut transporte_laptop =
            TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        let mut transporte_telefono =
            TransporteSincronizacionMemoria::nuevo("telefono", destino.clone());

        let ids_laptop = GeneradorIdsFalso::nuevo(vec!["lote-laptop".into()]);

        let ids_telefono = GeneradorIdsFalso::nuevo(vec!["lote-telefono".into()]);

        // 1. Laptop publica su cambio.
        let resultado_laptop = SincronizarLibro::nuevo(
            &mut laptop,
            &mut transporte_laptop,
            &cifrador,
            &formato,
            &reloj,
            &ids_laptop,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        // El destino estaba vacío: la laptop publica su ingreso y también la
        // cuenta común, que nadie había publicado todavía.
        assert_eq!(resultado_laptop.enviados, 2);
        assert_eq!(resultado_laptop.recibidos, 0);

        // 2. Teléfono recibe el ingreso de laptop y publica su gasto. La
        // cuenta común llegó en el lote, así que no la vuelve a publicar.
        let resultado_telefono = SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(resultado_telefono.enviados, 1);
        assert_eq!(resultado_telefono.recibidos, 1);

        // 3. Laptop recibe el gasto del teléfono.
        let ids_sin_nuevos = GeneradorIdsFalso::nuevo(Vec::new());

        let segunda_laptop = SincronizarLibro::nuevo(
            &mut laptop,
            &mut transporte_laptop,
            &cifrador,
            &formato,
            &reloj,
            &ids_sin_nuevos,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(segunda_laptop.enviados, 0);
        assert_eq!(segunda_laptop.recibidos, 1);

        // Ambos deben tener exactamente el mismo conjunto de eventos.
        let eventos_laptop = AlmacenEventos::listar(&laptop).unwrap();

        let eventos_telefono = AlmacenEventos::listar(&telefono).unwrap();

        assert_eq!(eventos_laptop, eventos_telefono);
        assert_eq!(eventos_laptop.len(), 3);

        assert!(eventos_laptop.contains(&cuenta));
        assert!(eventos_laptop.contains(&ingreso_laptop));
        assert!(eventos_laptop.contains(&gasto_telefono));

        // Y, más importante, la lógica REAL de la aplicación debe
        // reconstruir exactamente el mismo saldo en ambos dispositivos.
        let cuentas_laptop = ListarCuentas::nuevo(&laptop).ejecutar().unwrap();

        let cuentas_telefono = ListarCuentas::nuevo(&telefono).ejecutar().unwrap();

        assert_eq!(cuentas_laptop, cuentas_telefono);

        assert_eq!(cuentas_laptop.cuentas.len(), 1);
        assert_eq!(cuentas_laptop.cuentas[0].saldo, "166.67");

        // 4. Repetir sincronización no modifica nada.
        let ids_vacios_laptop = GeneradorIdsFalso::nuevo(Vec::new());

        let ids_vacios_telefono = GeneradorIdsFalso::nuevo(Vec::new());

        let final_laptop = SincronizarLibro::nuevo(
            &mut laptop,
            &mut transporte_laptop,
            &cifrador,
            &formato,
            &reloj,
            &ids_vacios_laptop,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        let final_telefono = SincronizarLibro::nuevo(
            &mut telefono,
            &mut transporte_telefono,
            &cifrador,
            &formato,
            &reloj,
            &ids_vacios_telefono,
            "telefono",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(final_laptop.enviados, 0);
        assert_eq!(final_laptop.recibidos, 0);

        assert_eq!(final_telefono.enviados, 0);
        assert_eq!(final_telefono.recibidos, 0);

        // Siguen teniendo el mismo libro.
        assert_eq!(
            AlmacenEventos::listar(&laptop).unwrap(),
            AlmacenEventos::listar(&telefono).unwrap()
        );

        // Y siguen teniendo el mismo saldo.
        assert_eq!(
            ListarCuentas::nuevo(&laptop).ejecutar().unwrap(),
            ListarCuentas::nuevo(&telefono).ejecutar().unwrap()
        );
    }

    #[test]
    fn fallo_al_publicar_no_genera_otro_lote_tras_reiniciar() {
        let destino = DestinoSincronizacionMemoria::nuevo();

        let mut almacen = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(
            &mut almacen,
            evento("evento-1", "laptop", "Banco", "100.00"),
        )
        .unwrap();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        // Primera ejecución.
        //
        // El lote consigue escribirse, pero la publicación falla.
        let interno = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        let mut transporte = TransporteFallaAlPublicar { interno };

        let ids = GeneradorIdsFalso::nuevo(vec!["lote-1".into()]);

        let error = SincronizarLibro::nuevo(
            &mut almacen,
            &mut transporte,
            &cifrador,
            &formato,
            &reloj,
            &ids,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap_err();

        assert_eq!(
            error,
            ErrorSincronizarLibro::Transporte(ErrorTransporteSincronizacion::DestinoInaccesible)
        );

        // El lote sí quedó persistido.
        assert_eq!(destino.cantidad_lotes(), 1);

        // Y el evento ya quedó asociado a ese lote,
        // aunque todavía no hubo sincronización exitosa.
        assert_eq!(
            AlmacenSincronizacionLibro::eventos_ya_enviados(&almacen).unwrap(),
            vec!["evento-1".to_string()]
        );

        assert_eq!(
            AlmacenSincronizacionLibro::ultima_sincronizacion(&almacen).unwrap(),
            None
        );

        // Simulamos cerrar y volver a abrir la aplicación:
        // creamos otra instancia del transporte.
        let mut transporte_reinicio =
            TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        // No debe necesitar ningún ID nuevo.
        //
        // Si SincronizarLibro intentase generar otro lote,
        // este fake fallaría porque está vacío.
        let ids_reinicio = GeneradorIdsFalso::nuevo(Vec::new());

        let resultado = SincronizarLibro::nuevo(
            &mut almacen,
            &mut transporte_reinicio,
            &cifrador,
            &formato,
            &reloj,
            &ids_reinicio,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        assert_eq!(resultado.enviados, 0);
        assert_eq!(resultado.recibidos, 0);

        // Sigue existiendo UN SOLO lote.
        assert_eq!(destino.cantidad_lotes(), 1);

        assert_eq!(AlmacenEventos::listar(&almacen).unwrap().len(), 1);

        assert_eq!(
            AlmacenSincronizacionLibro::ultima_sincronizacion(&almacen).unwrap(),
            Some(MOMENTO.to_string())
        );
    }

    #[test]
    fn envia_solamente_eventos_que_faltan() {
        let destino = DestinoSincronizacionMemoria::nuevo();

        let mut transporte = TransporteSincronizacionMemoria::nuevo("laptop", destino.clone());

        let mut almacen = AlmacenEventosMemoria::nuevo();

        AlmacenEventos::guardar(
            &mut almacen,
            evento("evento-viejo", "laptop", "Cuenta vieja", "100.00"),
        )
        .unwrap();

        AlmacenEventos::guardar(
            &mut almacen,
            evento("evento-nuevo", "laptop", "Cuenta nueva", "50.00"),
        )
        .unwrap();

        // Simulamos que el evento viejo ya había sido incluido
        // en una sincronización anterior.
        AlmacenSincronizacionLibro::marcar_eventos_enviados(
            &mut almacen,
            &["evento-viejo".to_string()],
            MOMENTO,
        )
        .unwrap();

        let cifrador = CifradorLibroFalso::nuevo(FRASE);
        let formato = FormatoLibroFalso::default();
        let reloj = RelojFalso::nuevo(MOMENTO);

        let ids = GeneradorIdsFalso::nuevo(vec!["lote-nuevo".into()]);

        let resultado = SincronizarLibro::nuevo(
            &mut almacen,
            &mut transporte,
            &cifrador,
            &formato,
            &reloj,
            &ids,
            "laptop",
            FRASE,
        )
        .ejecutar()
        .unwrap();

        // Solo el evento que faltaba fue enviado.
        assert_eq!(resultado.enviados, 1);

        assert_eq!(destino.cantidad_lotes(), 1);

        let mut enviados = AlmacenSincronizacionLibro::eventos_ya_enviados(&almacen).unwrap();

        enviados.sort();

        assert_eq!(
            enviados,
            vec!["evento-nuevo".to_string(), "evento-viejo".to_string(),]
        );
    }
}
