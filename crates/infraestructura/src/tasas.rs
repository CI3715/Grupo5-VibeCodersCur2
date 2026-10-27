//! Guardar y leer los eventos de tasas de cambio (Entrega 4) sobre el
//! almacén genérico de [`crate::sqlite_eventos`].
//!
//! **Provisional**: `TasaRegistrada` y `TasaEliminada` son una forma mía
//! (Seijas), inferida de las firmas de comandos ya acordadas
//! (`registrar_tasa`/`eliminar_tasa`/`listar_tasas`), mientras Daniela no
//! suba el dominio real de `Tasa` (valor positivo con hasta 8 decimales,
//! monedas del catálogo y distintas, fecha no futura, fuente obligatoria).
//! Cuando ella lo suba, hay que reemplazar estos dos structs por los suyos
//! y ajustar los métodos de este archivo si la forma cambia; el almacén
//! genérico de abajo no debería necesitar tocarse.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::sqlite_eventos::{AlmacenEventosSqlite, ErrorAlmacen, EventoAlmacenado};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasaRegistrada {
    pub tasa_id: String,
    /// Código de la moneda de origen ("USD").
    pub origen: String,
    /// Código de la moneda de destino ("VES").
    pub destino: String,
    /// Texto con hasta 8 decimales ("887.00000000").
    pub valor: String,
    /// "AAAA-MM-DD".
    pub fecha: String,
    pub fuente: String,
}

impl TasaRegistrada {
    pub const TIPO: &str = "TasaRegistrada";
}

/// Marca una tasa como eliminada. El evento `TasaRegistrada` original no se
/// borra (los eventos son inmutables): simplemente deja de considerarse
/// vigente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasaEliminada {
    pub tasa_id: String,
}

impl TasaEliminada {
    pub const TIPO: &str = "TasaEliminada";
}

impl AlmacenEventosSqlite {
    pub fn insertar_tasa_registrada(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &TasaRegistrada,
    ) -> Result<bool, ErrorAlmacen> {
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: TasaRegistrada::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: None,
        })
    }

    /// Todas las tasas registradas (eliminadas o no), en orden de
    /// inserción.
    pub fn listar_tasas_registradas(&self) -> Result<Vec<TasaRegistrada>, ErrorAlmacen> {
        self.listar_por_tipo(TasaRegistrada::TIPO)?
            .into_iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    pub fn insertar_tasa_eliminada(
        &self,
        id: &str,
        registrado_en: &str,
        dispositivo: &str,
        evento: &TasaEliminada,
    ) -> Result<bool, ErrorAlmacen> {
        let datos = serde_json::to_string(evento).map_err(ErrorAlmacen::FormatoEvento)?;

        self.insertar(&EventoAlmacenado {
            id: id.to_string(),
            tipo: TasaEliminada::TIPO.to_string(),
            registrado_en: registrado_en.to_string(),
            dispositivo: dispositivo.to_string(),
            datos,
            cuenta_id: None,
        })
    }

    pub fn listar_tasas_eliminadas(&self) -> Result<Vec<TasaEliminada>, ErrorAlmacen> {
        self.listar_por_tipo(TasaEliminada::TIPO)?
            .into_iter()
            .map(|evento| serde_json::from_str(&evento.datos).map_err(ErrorAlmacen::FormatoEvento))
            .collect()
    }

    /// Tasas vigentes (no eliminadas) del par (`origen`, `destino`), en
    /// orden de inserción.
    pub fn listar_tasas_vigentes_del_par(
        &self,
        origen: &str,
        destino: &str,
    ) -> Result<Vec<TasaRegistrada>, ErrorAlmacen> {
        let eliminadas: HashSet<String> = self
            .listar_tasas_eliminadas()?
            .into_iter()
            .map(|evento| evento.tasa_id)
            .collect();

        Ok(self
            .listar_tasas_registradas()?
            .into_iter()
            .filter(|tasa| {
                tasa.origen == origen
                    && tasa.destino == destino
                    && !eliminadas.contains(&tasa.tasa_id)
            })
            .collect())
    }

    /// La tasa vigente más reciente del par (`origen`, `destino`), si
    /// existe. "Más reciente" se determina por orden de inserción, no por
    /// la fecha que trae el evento.
    pub fn tasa_vigente_del_par(
        &self,
        origen: &str,
        destino: &str,
    ) -> Result<Option<TasaRegistrada>, ErrorAlmacen> {
        Ok(self
            .listar_tasas_vigentes_del_par(origen, destino)?
            .into_iter()
            .next_back())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tasa_de_prueba(id: &str, origen: &str, destino: &str, valor: &str) -> TasaRegistrada {
        TasaRegistrada {
            tasa_id: id.to_string(),
            origen: origen.to_string(),
            destino: destino.to_string(),
            valor: valor.to_string(),
            fecha: "2026-10-23".to_string(),
            fuente: "BCV".to_string(),
        }
    }

    #[test]
    fn insertar_y_listar_tasa_registrada() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = tasa_de_prueba("tasa-1", "USD", "VES", "887.00000000");

        let era_nueva = almacen
            .insertar_tasa_registrada("e-1", "2026-10-23T00:00:00Z", "dispositivo-prueba", &evento)
            .expect("no se pudo insertar");
        assert!(era_nueva);

        let tasas = almacen
            .listar_tasas_registradas()
            .expect("no se pudo listar");
        assert_eq!(tasas, vec![evento]);
    }

    #[test]
    fn insertar_tasa_dos_veces_es_idempotente() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
        let evento = tasa_de_prueba("tasa-1", "USD", "VES", "887.00000000");

        assert!(
            almacen
                .insertar_tasa_registrada(
                    "e-1",
                    "2026-10-23T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("primera inserción falló")
        );
        assert!(
            !almacen
                .insertar_tasa_registrada(
                    "e-1",
                    "2026-10-23T00:00:00Z",
                    "dispositivo-prueba",
                    &evento
                )
                .expect("segunda inserción falló")
        );
    }

    #[test]
    fn tasa_vigente_del_par_es_la_mas_reciente_por_insercion() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        for (id, valor) in [("tasa-1", "880.00"), ("tasa-2", "887.00")] {
            almacen
                .insertar_tasa_registrada(
                    id,
                    "2026-10-23T00:00:00Z",
                    "dispositivo-prueba",
                    &tasa_de_prueba(id, "USD", "VES", valor),
                )
                .expect("no se pudo insertar");
        }

        let vigente = almacen
            .tasa_vigente_del_par("USD", "VES")
            .expect("no se pudo consultar")
            .expect("debería haber una tasa vigente");

        assert_eq!(vigente.tasa_id, "tasa-2");
        assert_eq!(vigente.valor, "887.00");
    }

    #[test]
    fn eliminar_una_tasa_la_saca_de_las_vigentes() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar_tasa_registrada(
                "e-1",
                "2026-10-23T00:00:00Z",
                "dispositivo-prueba",
                &tasa_de_prueba("tasa-1", "USD", "VES", "887.00"),
            )
            .expect("no se pudo insertar");
        almacen
            .insertar_tasa_eliminada(
                "e-2",
                "2026-10-23T00:00:00Z",
                "dispositivo-prueba",
                &TasaEliminada {
                    tasa_id: "tasa-1".to_string(),
                },
            )
            .expect("no se pudo insertar");

        assert_eq!(
            almacen
                .tasa_vigente_del_par("USD", "VES")
                .expect("no se pudo consultar"),
            None
        );
        // El evento original sigue existiendo: los eventos son inmutables,
        // "eliminar" solo lo saca de las vigentes.
        assert_eq!(
            almacen
                .listar_tasas_registradas()
                .expect("no se pudo listar")
                .len(),
            1
        );
    }

    #[test]
    fn ignora_tasas_de_otros_pares() {
        let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

        almacen
            .insertar_tasa_registrada(
                "e-1",
                "2026-10-23T00:00:00Z",
                "dispositivo-prueba",
                &tasa_de_prueba("tasa-1", "USD", "VES", "887.00"),
            )
            .expect("no se pudo insertar");
        almacen
            .insertar_tasa_registrada(
                "e-2",
                "2026-10-23T00:00:00Z",
                "dispositivo-prueba",
                &tasa_de_prueba("tasa-2", "EUR", "VES", "960.00"),
            )
            .expect("no se pudo insertar");

        let del_par = almacen
            .listar_tasas_vigentes_del_par("USD", "VES")
            .expect("no se pudo listar");

        assert_eq!(del_par.len(), 1);
        assert_eq!(del_par[0].tasa_id, "tasa-1");
    }
}
