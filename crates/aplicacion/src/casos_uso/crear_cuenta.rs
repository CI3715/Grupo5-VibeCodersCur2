use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::{Cuenta, ErrorCuenta, IdCuenta, TipoCuenta, buscar_moneda};

use super::monedas::monedas_disponibles;

/// Error que puede producir el caso de uso CrearCuenta.
#[derive(Debug)]
pub enum ErrorCrearCuenta<E> {
    Validacion(ErrorCuenta),
    Almacen(E),
}

/// Permite convertir automáticamente un ErrorCuenta del dominio
/// en un ErrorCrearCuenta::Validacion.
impl<E> From<ErrorCuenta> for ErrorCrearCuenta<E> {
    fn from(error: ErrorCuenta) -> Self {
        Self::Validacion(error)
    }
}

/// Datos de entrada necesarios para crear una cuenta.
pub struct SolicitudCrearCuenta {
    pub nombre: String,
    pub tipo: String,
    pub moneda: String,
    pub saldo_inicial: String,
}

/// Caso de uso encargado de crear una cuenta.
pub struct CrearCuenta<'a, A, R, G, D>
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

impl<'a, A, R, G, D> CrearCuenta<'a, A, R, G, D>
where
    A: AlmacenEventos,
    R: Reloj,
    G: GeneradorIds,
    D: IdentificadorDispositivo,
{
    /// Construye el caso de uso recibiendo las dependencias
    /// necesarias mediante sus puertos.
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

    /// Valida y crea una nueva cuenta, genera su evento CuentaCreada
    /// y lo almacena en el libro de eventos.
    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudCrearCuenta,
    ) -> Result<Cuenta, ErrorCrearCuenta<A::Error>> {
        // Recupera los eventos existentes: dan las monedas disponibles
        // (de fabrica y propias) y los nombres de cuenta ya usados.
        let eventos = self.almacen.listar().map_err(ErrorCrearCuenta::Almacen)?;

        let catalogo = monedas_disponibles(&eventos);

        // Convierte el tipo recibido como texto al TipoCuenta del dominio.
        let tipo = TipoCuenta::desde_codigo(&solicitud.tipo)?;

        let moneda = buscar_moneda(&catalogo, &solicitud.moneda)?;

        let id_cuenta = self.generador_ids.generar();

        // Delega al dominio la creación y validación de la cuenta.
        let cuenta = Cuenta::crear(
            IdCuenta::nuevo(&id_cuenta),
            &solicitud.nombre,
            tipo,
            &moneda,
            &solicitud.saldo_inicial,
        )?;

        // Solo los eventos CuentaCreada participan en la validación
        // de nombres repetidos. Los demás eventos del libro se ignoran.
        if eventos.iter().any(|evento| match &evento.datos {
            DatosEvento::CuentaCreada(datos) => cuenta.tiene_nombre(&datos.nombre),
            _ => false,
        }) {
            return Err(ErrorCrearCuenta::Validacion(ErrorCuenta::NombreRepetido {
                nombre: cuenta.nombre().to_string(),
            }));
        }

        // Obtiene los datos específicos del evento CuentaCreada.
        let datos = cuenta.evento_creacion();

        // Completa el evento con sus metadatos:
        // identificador, momento y dispositivo de origen.
        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),

            // Se identifica explícitamente qué tipo de evento
            // estamos agregando al libro general.
            datos: DatosEvento::CuentaCreada(datos),
        };

        // Persiste el evento mediante el puerto de almacenamiento.
        self.almacen
            .guardar(evento)
            .map_err(ErrorCrearCuenta::Almacen)?;

        // Devuelve la cuenta creada al caller.
        Ok(cuenta)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };
    use crate::puertos::AlmacenEventos;

    use dominio::libro::TipoCuenta;

    #[test]
    fn crea_una_cuenta_valida_y_guarda_su_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

        let generador_ids =
            GeneradorIdsFalso::nuevo(vec!["cuenta-001".to_string(), "evento-001".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let solicitud = SolicitudCrearCuenta {
            nombre: "Banesco".to_string(),
            tipo: "banco".to_string(),
            moneda: "USD".to_string(),
            saldo_inicial: "100.00".to_string(),
        };

        let cuenta = {
            let mut caso_uso =
                CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

            caso_uso.ejecutar(solicitud).unwrap()
        };

        assert_eq!(cuenta.id().valor(), "cuenta-001");
        assert_eq!(cuenta.nombre(), "Banesco");
        assert_eq!(cuenta.tipo(), TipoCuenta::Banco);
        assert_eq!(cuenta.moneda().codigo(), "USD");
        assert_eq!(cuenta.saldo_inicial().cantidad().to_string(), "100.00");

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);

        let evento = &eventos[0];

        assert_eq!(evento.id, "evento-001");
        assert_eq!(evento.momento, "2026-10-18T12:00:00Z");
        assert_eq!(evento.dispositivo_origen, "dispositivo-test");

        // Verifica que el evento almacenado sea específicamente
        // un CuentaCreada antes de revisar sus datos internos.
        let DatosEvento::CuentaCreada(datos) = &evento.datos else {
            panic!("se esperaba un evento CuentaCreada");
        };

        assert_eq!(datos.cuenta_id, "cuenta-001");
        assert_eq!(datos.nombre, "Banesco");
        assert_eq!(datos.tipo, TipoCuenta::Banco);
        assert_eq!(datos.moneda, "USD");
        assert_eq!(datos.saldo_inicial, "100.00");
    }

    #[test]
    fn rechaza_nombre_vacio_o_solo_con_espacios() {
        for nombre in ["", "   "] {
            let mut almacen = AlmacenEventosMemoria::nuevo();

            let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

            let generador_ids = GeneradorIdsFalso::nuevo(vec!["cuenta-001".to_string()]);

            let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

            let solicitud = SolicitudCrearCuenta {
                nombre: nombre.to_string(),
                tipo: "banco".to_string(),
                moneda: "USD".to_string(),
                saldo_inicial: "100.00".to_string(),
            };

            let error = {
                let mut caso_uso =
                    CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

                caso_uso.ejecutar(solicitud).unwrap_err()
            };

            match error {
                ErrorCrearCuenta::Validacion(ErrorCuenta::NombreVacio) => {}
                otro => panic!("Se esperaba NombreVacio, se obtuvo: {otro:?}"),
            }

            assert!(almacen.listar().unwrap().is_empty());
        }
    }

    #[test]
    fn rechaza_nombre_repetido_sin_distinguir_mayusculas() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

        let generador_ids = GeneradorIdsFalso::nuevo(vec![
            "cuenta-001".to_string(),
            "evento-001".to_string(),
            "cuenta-002".to_string(),
        ]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        {
            let mut caso_uso =
                CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

            caso_uso
                .ejecutar(SolicitudCrearCuenta {
                    nombre: "Banesco".to_string(),
                    tipo: "banco".to_string(),
                    moneda: "USD".to_string(),
                    saldo_inicial: "100.00".to_string(),
                })
                .unwrap();
        }

        let error = {
            let mut caso_uso =
                CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

            caso_uso
                .ejecutar(SolicitudCrearCuenta {
                    nombre: "BANESCO".to_string(),
                    tipo: "banco".to_string(),
                    moneda: "USD".to_string(),
                    saldo_inicial: "50.00".to_string(),
                })
                .unwrap_err()
        };

        match error {
            ErrorCrearCuenta::Validacion(ErrorCuenta::NombreRepetido { .. }) => {}
            otro => panic!("Se esperaba NombreRepetido, se obtuvo: {otro:?}"),
        }

        assert_eq!(almacen.listar().unwrap().len(), 1);
    }

    #[test]
    fn rechaza_moneda_desconocida() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");
        let generador_ids = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let error = {
            let mut caso_uso =
                CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

            caso_uso
                .ejecutar(SolicitudCrearCuenta {
                    nombre: "Cuenta".to_string(),
                    tipo: "banco".to_string(),
                    moneda: "XYZ".to_string(),
                    saldo_inicial: "100.00".to_string(),
                })
                .unwrap_err()
        };

        match error {
            ErrorCrearCuenta::Validacion(ErrorCuenta::MonedaDesconocida { codigo }) => {
                assert_eq!(codigo, "XYZ");
            }

            otro => panic!("Se esperaba MonedaDesconocida, se obtuvo: {otro:?}"),
        }

        assert!(almacen.listar().unwrap().is_empty());
    }

    #[test]
    fn rechaza_saldo_con_demasiados_decimales() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

        let generador_ids = GeneradorIdsFalso::nuevo(vec!["cuenta-001".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let error = {
            let mut caso_uso =
                CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

            caso_uso
                .ejecutar(SolicitudCrearCuenta {
                    nombre: "Banesco".to_string(),
                    tipo: "banco".to_string(),
                    moneda: "USD".to_string(),
                    saldo_inicial: "10.005".to_string(),
                })
                .unwrap_err()
        };

        match error {
            ErrorCrearCuenta::Validacion(ErrorCuenta::SaldoInicialInvalido(_)) => {}

            otro => panic!("Se esperaba SaldoInicialInvalido, se obtuvo: {otro:?}"),
        }

        assert!(almacen.listar().unwrap().is_empty());
    }

    #[test]
    fn rechaza_saldo_inicial_negativo() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-10-18T12:00:00Z");

        let generador_ids =
            GeneradorIdsFalso::nuevo(vec!["cuenta-001".to_string(), "evento-001".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-test");

        let resultado = {
            let mut caso_uso =
                CrearCuenta::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo);

            caso_uso.ejecutar(SolicitudCrearCuenta {
                nombre: "Banesco".to_string(),
                tipo: "banco".to_string(),
                moneda: "USD".to_string(),
                saldo_inicial: "-10.00".to_string(),
            })
        };

        assert!(
            matches!(
                resultado,
                Err(ErrorCrearCuenta::Validacion(
                    ErrorCuenta::SaldoInicialNegativo
                ))
            ),
            "Un saldo inicial negativo debe rechazarse"
        );

        assert!(almacen.listar().unwrap().is_empty());
    }
}
