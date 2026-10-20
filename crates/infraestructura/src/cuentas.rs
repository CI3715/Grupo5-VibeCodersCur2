//! Adaptador entre el evento de dominio [`CuentaCreada`] y el almacén
//! genérico de [`crate::sqlite_eventos`].
//!
//! Este módulo solo sabe convertir el evento a JSON y de vuelta; no decide
//! el `id` del evento, el momento en que ocurrió ni el dispositivo de
//! origen (eso lo da quien llama, ej. un caso de uso de `aplicacion`).

use dominio::libro::CuentaCreada;

use crate::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen, EventoAlmacenado};

impl AlmacenEventosSqlite {
    /// Guarda un evento `CuentaCreada`. Igual que [`AlmacenEventosSqlite::insertar`]:
    /// devuelve `true` si era nuevo, `false` si ya existía un evento con ese `id`.
    pub fn insertar_cuenta_creada(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &CuentaCreada,
    ) -> Result<bool, ErrorAlmacen> {
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: CuentaCreada::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
        })
    }

    /// Lista todos los eventos `CuentaCreada` guardados, en orden de inserción.
    pub fn listar_cuentas_creadas(&self) -> Result<Vec<CuentaCreada>, ErrorAlmacen> {
        self.listar_por_tipo(CuentaCreada::TIPO)?
            .iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dominio::libro::TipoCuenta;

    fn evento_de_prueba(cuenta_id: &str) -> CuentaCreada {
        CuentaCreada {
            cuenta_id: cuenta_id.to_string(),
            nombre: "Efectivo".to_string(),
            tipo: TipoCuenta::Efectivo,
            moneda: "USD".to_string(),
            saldo_inicial: "100.00".to_string(),
        }
    }

    #[test]
    fn insertar_y_leer_devuelve_el_mismo_evento() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = evento_de_prueba("c-1");

        let era_nuevo = almacen
            .insertar_cuenta_creada("e-1", "2026-01-01T00:00:00Z", "dispositivo-prueba", &evento)
            .expect("no se pudo insertar");
        assert!(era_nuevo);

        let eventos = almacen.listar_cuentas_creadas().expect("no se pudo listar");
        assert_eq!(eventos, vec![evento]);
    }

    #[test]
    fn insertar_el_mismo_id_dos_veces_es_idempotente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = evento_de_prueba("c-1");

        assert!(
            almacen
                .insertar_cuenta_creada(
                    "e-1",
                    "2026-01-01T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("primera inserción falló")
        );
        assert!(
            !almacen
                .insertar_cuenta_creada(
                    "e-1",
                    "2026-01-01T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("segunda inserción falló")
        );

        assert_eq!(almacen.listar().expect("no se pudo listar").len(), 1);
    }

    #[test]
    fn listar_cuentas_creadas_no_incluye_otros_tipos_de_evento() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        almacen
            .insertar_cuenta_creada(
                "e-1",
                "2026-01-01T00:00:00Z",
                "dispositivo-prueba",
                &evento_de_prueba("c-1"),
            )
            .expect("no se pudo insertar");
        almacen
            .insertar(&EventoAlmacenado {
                id: "e-2".to_string(),
                tipo: "OtroEvento".to_string(),
                registrado_en: "2026-01-01T00:00:00Z".to_string(),
                dispositivo: "dispositivo-prueba".to_string(),
                datos: "{}".to_string(),
            })
            .expect("no se pudo insertar");

        let eventos = almacen.listar_cuentas_creadas().expect("no se pudo listar");
        assert_eq!(eventos.len(), 1);
    }
}
