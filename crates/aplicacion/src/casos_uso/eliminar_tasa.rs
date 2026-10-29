use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::TasaEliminada;

/// Errores que puede producir EliminarTasa.
#[derive(Debug)]
pub enum ErrorEliminarTasa<E> {
    /// La tasa no existe o ya había sido eliminada.
    TasaNoExiste { tasa_id: String },

    /// Error del almacén de eventos.
    Almacen(E),
}

impl<E> ErrorEliminarTasa<E> {
    /// El identificador de la tasa no forma parte
    /// de los campos de registro de una tasa.
    pub fn campo(&self) -> Option<&str> {
        None
    }
}

/// Caso de uso encargado de eliminar lógicamente una tasa.
///
/// No modifica ni borra TasaRegistrada.
/// Registra un nuevo evento TasaEliminada.
pub struct EliminarTasa<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    almacen: &'a mut A,
    reloj: &'a R,
    generador_ids: &'a G,
    dispositivo: &'a D,
}

impl<'a, A, R, G, D> EliminarTasa<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    pub fn nuevo(
        almacen: &'a mut A,
        reloj: &'a R,
        generador_ids: &'a G,
        dispositivo: &'a D,
    ) -> Self {
        Self {
            almacen,
            reloj,
            generador_ids,
            dispositivo,
        }
    }

    /// Registra TasaEliminada si la tasa existe
    /// y todavía se encuentra activa.
    pub fn ejecutar(&mut self, tasa_id: &str) -> Result<(), ErrorEliminarTasa<A::Error>> {
        let eventos = self.almacen.listar().map_err(ErrorEliminarTasa::Almacen)?;

        // Verificamos que exista el registro original.
        let fue_registrada = eventos.iter().any(|evento| {
            matches!(
                &evento.datos,
                DatosEvento::TasaRegistrada(datos)
                    if datos.tasa_id == tasa_id
            )
        });

        // Una tasa que ya posee TasaEliminada
        // deja de formar parte de las tasas activas.
        let ya_fue_eliminada = eventos.iter().any(|evento| {
            matches!(
                &evento.datos,
                DatosEvento::TasaEliminada(datos)
                    if datos.tasa_id == tasa_id
            )
        });

        if !fue_registrada || ya_fue_eliminada {
            return Err(ErrorEliminarTasa::TasaNoExiste {
                tasa_id: tasa_id.to_string(),
            });
        }

        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),

            datos: DatosEvento::TasaEliminada(TasaEliminada {
                tasa_id: tasa_id.to_string(),
            }),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorEliminarTasa::Almacen)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    use crate::puertos::{AlmacenEventos, DatosEvento, EventoLibro};

    use dominio::libro::TasaRegistrada;

    /// Inserta una tasa previa para probar
    /// EliminarTasa de forma aislada.
    fn guardar_tasa(almacen: &mut AlmacenEventosMemoria) {
        almacen
            .guardar(EventoLibro {
                id: "evento-registro".to_string(),
                momento: "2026-10-20T10:00:00Z".to_string(),
                dispositivo_origen: "test".to_string(),

                datos: DatosEvento::TasaRegistrada(TasaRegistrada {
                    tasa_id: "tasa-1".to_string(),
                    origen: "USD".to_string(),
                    destino: "VES".to_string(),
                    valor: "887.00".to_string(),
                    fecha: "2026-10-20".to_string(),
                    fuente: "BCV".to_string(),
                }),
            })
            .unwrap();
    }

    #[test]
    fn elimina_una_tasa_mediante_un_nuevo_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        guardar_tasa(&mut almacen);

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["evento-eliminacion".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        {
            let mut caso = EliminarTasa::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar("tasa-1").unwrap();
        }

        let eventos = almacen.listar().unwrap();

        // El registro original permanece.
        assert_eq!(eventos.len(), 2);

        assert!(matches!(
            &eventos[1].datos,
            DatosEvento::TasaEliminada(datos)
                if datos.tasa_id == "tasa-1"
        ));
    }

    #[test]
    fn rechaza_una_tasa_inexistente() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso = EliminarTasa::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar("no-existe").unwrap_err()
        };

        assert!(matches!(error, ErrorEliminarTasa::TasaNoExiste { .. }));
    }
}
