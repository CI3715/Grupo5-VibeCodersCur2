//! Guardar y leer los eventos de moneda base y monedas propias (Entrega 4)
//! sobre el almacén genérico de [`crate::sqlite_eventos`].
//!
//! **Provisional**: `MonedaCreada` es una forma mía (Seijas), mientras
//! Rojas no suba el dominio real de monedas propias (código de 3 a 5
//! letras mayúsculas único, decimales de 0 a 8). `MonedaBaseCambiada`
//! también es provisional hasta que Daniela suba `CambiarMonedaBase`.
//! Cuando suban las suyas, hay que reemplazar estos dos structs y ajustar
//! los métodos de este archivo si la forma cambia.

use serde::{Deserialize, Serialize};

use crate::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen, EventoAlmacenado};

/// Moneda base cuando no hay ningún evento `MonedaBaseCambiada` guardado.
pub const MONEDA_BASE_POR_DEFECTO: &str = "USD";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonedaBaseCambiada {
    pub codigo: String,
}

impl MonedaBaseCambiada {
    pub const TIPO: &str = "MonedaBaseCambiada";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonedaCreada {
    pub codigo: String,
    pub nombre: String,
    pub simbolo: String,
    pub decimales: u32,
}

impl MonedaCreada {
    pub const TIPO: &str = "MonedaCreada";
}

impl AlmacenEventosSqlite {
    pub fn insertar_moneda_base_cambiada(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &MonedaBaseCambiada,
    ) -> Result<bool, ErrorAlmacen> {
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: MonedaBaseCambiada::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: None,
        })
    }

    /// Todos los cambios de moneda base, en orden de inserción.
    pub fn listar_cambios_de_moneda_base(&self) -> Result<Vec<MonedaBaseCambiada>, ErrorAlmacen> {
        self.listar_por_tipo(MonedaBaseCambiada::TIPO)?
            .into_iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    /// El código de la moneda base vigente: el del `MonedaBaseCambiada`
    /// más reciente (por orden de inserción), o
    /// [`MONEDA_BASE_POR_DEFECTO`] si todavía no hay ninguno.
    pub fn moneda_base_actual(&self) -> Result<String, ErrorAlmacen> {
        Ok(self
            .listar_cambios_de_moneda_base()?
            .into_iter()
            .next_back()
            .map(|evento| evento.codigo)
            .unwrap_or_else(|| MONEDA_BASE_POR_DEFECTO.to_string()))
    }

    pub fn insertar_moneda_creada(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &MonedaCreada,
    ) -> Result<bool, ErrorAlmacen> {
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: MonedaCreada::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: None,
        })
    }

    /// Todas las monedas propias creadas, en orden de inserción.
    pub fn listar_monedas_creadas(&self) -> Result<Vec<MonedaCreada>, ErrorAlmacen> {
        self.listar_por_tipo(MonedaCreada::TIPO)?
            .into_iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moneda_base_es_usd_cuando_no_hay_ningun_evento() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        assert_eq!(
            almacen.moneda_base_actual().expect("no se pudo consultar"),
            "USD"
        );
    }

    #[test]
    fn moneda_base_actual_es_la_mas_reciente_por_insercion() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        for codigo in ["EUR", "VES"] {
            almacen
                .insertar_moneda_base_cambiada(
                    &format!("e-{codigo}"),
                    "2026-10-23T00:00:00Z",
                    "dispositivo-prueba",
                    &MonedaBaseCambiada {
                        codigo: codigo.to_string(),
                    },
                )
                .expect("no se pudo insertar");
        }

        assert_eq!(
            almacen.moneda_base_actual().expect("no se pudo consultar"),
            "VES"
        );
    }

    #[test]
    fn insertar_y_listar_moneda_creada() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = MonedaCreada {
            codigo: "COP".to_string(),
            nombre: "Peso colombiano".to_string(),
            simbolo: "$".to_string(),
            decimales: 2,
        };

        let era_nueva = almacen
            .insertar_moneda_creada("e-1", "2026-10-23T00:00:00Z", "dispositivo-prueba", &evento)
            .expect("no se pudo insertar");
        assert!(era_nueva);

        let monedas = almacen.listar_monedas_creadas().expect("no se pudo listar");
        assert_eq!(monedas, vec![evento]);
    }

    #[test]
    fn insertar_moneda_creada_dos_veces_es_idempotente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = MonedaCreada {
            codigo: "COP".to_string(),
            nombre: "Peso colombiano".to_string(),
            simbolo: "$".to_string(),
            decimales: 2,
        };

        assert!(
            almacen
                .insertar_moneda_creada(
                    "e-1",
                    "2026-10-23T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("primera inserción falló")
        );
        assert!(
            !almacen
                .insertar_moneda_creada(
                    "e-1",
                    "2026-10-23T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("segunda inserción falló")
        );
    }
}
