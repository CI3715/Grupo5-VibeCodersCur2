use std::convert::Infallible;

use crate::puertos::{AlmacenEventos, EventoLibro};

#[derive(Debug, Default)]
pub struct AlmacenEventosMemoria {
    eventos: Vec<EventoLibro>,
}

impl AlmacenEventosMemoria {
    pub fn nuevo() -> Self {
        Self::default()
    }
}

impl AlmacenEventos for AlmacenEventosMemoria {
    type Error = Infallible;

    fn guardar(&mut self, evento: EventoLibro) -> Result<(), Self::Error> {
        let ya_existe = self
            .eventos
            .iter()
            .any(|existente| existente.id == evento.id);

        if !ya_existe {
            self.eventos.push(evento);
        }

        Ok(())
    }

    fn listar(&self) -> Result<Vec<EventoLibro>, Self::Error> {
        Ok(self.eventos.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puertos::AlmacenEventos;
    use dominio::libro::{CuentaCreada, TipoCuenta};

    fn evento(id: &str) -> EventoLibro {
        EventoLibro {
            id: id.to_string(),
            momento: "2026-10-18T12:00:00Z".to_string(),
            dispositivo_origen: "dispositivo-test".to_string(),
            datos: CuentaCreada {
                cuenta_id: "cuenta-001".to_string(),
                nombre: "Banesco".to_string(),
                tipo: TipoCuenta::Banco,
                moneda: "USD".to_string(),
                saldo_inicial: "100.00".to_string(),
            },
        }
    }

    #[test]
    fn guarda_y_lista_eventos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen.guardar(evento("evento-001")).unwrap();

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].id, "evento-001");
    }

    #[test]
    fn no_duplica_un_evento_con_el_mismo_id() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        almacen.guardar(evento("evento-001")).unwrap();
        almacen.guardar(evento("evento-001")).unwrap();

        let eventos = almacen.listar().unwrap();

        assert_eq!(eventos.len(), 1);
    }
}
