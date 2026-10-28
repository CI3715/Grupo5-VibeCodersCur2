use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use dominio::libro::MonedaBaseCambiada;

use super::monedas::monedas_disponibles;

/// Errores que puede producir CambiarMonedaBase.
#[derive(Debug)]
pub enum ErrorCambiarMonedaBase<E> {
    /// El código indicado no pertenece al catálogo.
    MonedaNoExiste { codigo: String },

    /// Error producido por el almacén.
    Almacen(E),
}

impl<E> ErrorCambiarMonedaBase<E> {
    /// Permite a la interfaz asociar el error
    /// al campo correspondiente.
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::MonedaNoExiste { .. } => Some("codigo"),

            Self::Almacen(_) => None,
        }
    }
}

/// Caso de uso que cambia la moneda utilizada
/// para presentar el patrimonio consolidado.
///
/// Cambiar la base no modifica cuentas,
/// movimientos ni saldos existentes.
pub struct CambiarMonedaBase<'a, A, R, G, D>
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

impl<'a, A, R, G, D> CambiarMonedaBase<'a, A, R, G, D>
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

    /// Valida que la moneda pertenezca al catálogo
    /// y registra MonedaBaseCambiada.
    pub fn ejecutar(&mut self, codigo: &str) -> Result<String, ErrorCambiarMonedaBase<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorCambiarMonedaBase::Almacen)?;

        let catalogo = monedas_disponibles(&eventos);

        // Normalizamos igual que las monedas del dominio.
        let codigo = codigo.trim().to_uppercase();

        let existe = catalogo.iter().any(|moneda| moneda.codigo() == codigo);

        if !existe {
            return Err(ErrorCambiarMonedaBase::MonedaNoExiste { codigo });
        }

        // Cambiar la base solamente agrega un nuevo evento.
        // No se toca ningún saldo ni movimiento.
        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),

            datos: DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                codigo: codigo.clone(),
            }),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorCambiarMonedaBase::Almacen)?;

        Ok(codigo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };

    use crate::puertos::{AlmacenEventos, DatosEvento};

    #[test]
    fn cambia_la_moneda_base_registrando_un_evento() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec!["evento-base-1".to_string()]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let resultado = {
            let mut caso = CambiarMonedaBase::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar("ves").unwrap()
        };

        // El código se normaliza.
        assert_eq!(resultado, "VES");

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);

        let DatosEvento::MonedaBaseCambiada(datos) = &eventos[0].datos else {
            panic!("se esperaba MonedaBaseCambiada");
        };

        assert_eq!(datos.codigo, "VES");
    }

    #[test]
    fn rechaza_una_moneda_que_no_existe() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        let error = {
            let mut caso = CambiarMonedaBase::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar("ABC").unwrap_err()
        };

        assert_eq!(error.campo(), Some("codigo"));

        // Si la moneda no existe, no debe
        // registrarse ningún cambio.
        assert!(almacen.listar().unwrap().is_empty());
    }

    #[test]
    fn cambiar_la_base_no_modifica_eventos_anteriores() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        let reloj = RelojFalso::nuevo("2026-10-28T10:00:00Z");

        let generador = GeneradorIdsFalso::nuevo(vec![
            "evento-base-1".to_string(),
            "evento-base-2".to_string(),
        ]);

        let dispositivo = IdentificadorDispositivoFalso::nuevo("test");

        {
            let mut caso = CambiarMonedaBase::nuevo(&mut almacen, &reloj, &generador, &dispositivo);

            caso.ejecutar("EUR").unwrap();
            caso.ejecutar("USD").unwrap();
        }

        let eventos = almacen.listar().unwrap();

        // Ambos cambios siguen presentes:
        // el primero nunca fue editado ni eliminado.
        assert_eq!(eventos.len(), 2);

        assert!(matches!(
            &eventos[0].datos,
            DatosEvento::MonedaBaseCambiada(
                datos
            ) if datos.codigo == "EUR"
        ));

        assert!(matches!(
            &eventos[1].datos,
            DatosEvento::MonedaBaseCambiada(
                datos
            ) if datos.codigo == "USD"
        ));
    }
}
