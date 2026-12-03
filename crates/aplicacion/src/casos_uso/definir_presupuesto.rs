use chrono::NaiveDate;
use dominio::cambio::Monto;
use dominio::libro::{PresupuestoDefinido, TipoMovimiento};
use rust_decimal::Decimal;

use crate::puertos::{
    AlmacenEventos, DatosEvento, EventoLibro, GeneradorIds, IdentificadorDispositivo, Reloj,
};

use super::monedas::{moneda_base_vigente, monedas_disponibles};
use super::proyeccion_categorias::proyectar_categorias;

pub struct SolicitudDefinirPresupuesto {
    pub categoria_id: String,
    pub limite: String,
    pub umbral: Option<String>,
    pub desde_mes: Option<String>,
}

#[derive(Debug)]
pub enum ErrorDefinirPresupuesto<E> {
    CategoriaNoExiste,
    CategoriaNoDisponible,
    CategoriaNoEsGasto,
    LimiteInvalido,
    UmbralInvalido,
    MesInvalido,
    MesPasado,
    MonedaBaseNoExiste,
    Almacen(E),
}

impl<E> ErrorDefinirPresupuesto<E> {
    pub fn campo(&self) -> Option<&str> {
        match self {
            Self::CategoriaNoExiste | Self::CategoriaNoDisponible | Self::CategoriaNoEsGasto => {
                Some("categoria_id")
            }

            Self::LimiteInvalido => Some("limite"),
            Self::UmbralInvalido => Some("umbral"),

            Self::MesInvalido | Self::MesPasado => Some("desde_mes"),

            Self::MonedaBaseNoExiste | Self::Almacen(_) => None,
        }
    }
}

pub struct DefinirPresupuesto<'a, A, R, G, D>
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

impl<'a, A, R, G, D> DefinirPresupuesto<'a, A, R, G, D>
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

    pub fn ejecutar(
        &mut self,
        solicitud: SolicitudDefinirPresupuesto,
    ) -> Result<PresupuestoDefinido, ErrorDefinirPresupuesto<A::Error>> {
        let eventos = self
            .almacen
            .listar()
            .map_err(ErrorDefinirPresupuesto::Almacen)?;

        // Validamos la categoría usando su estado actual.
        let categorias = proyectar_categorias(&eventos);

        let categoria = categorias
            .iter()
            .find(|c| c.id == solicitud.categoria_id)
            .ok_or(ErrorDefinirPresupuesto::CategoriaNoExiste)?;

        if categoria.archivada || categoria.eliminada {
            return Err(ErrorDefinirPresupuesto::CategoriaNoDisponible);
        }

        if categoria.tipo != TipoMovimiento::Gasto {
            return Err(ErrorDefinirPresupuesto::CategoriaNoEsGasto);
        }

        // La moneda no la decide el usuario:
        // usamos la moneda base vigente.
        let codigo_moneda = moneda_base_vigente(&eventos);

        let catalogo = monedas_disponibles(&eventos);

        let moneda = catalogo
            .iter()
            .find(|m| m.codigo() == codigo_moneda)
            .ok_or(ErrorDefinirPresupuesto::MonedaBaseNoExiste)?;

        // Monto exacto, sin float ni redondeo.
        let monto = Monto::desde_texto(&solicitud.limite, moneda)
            .map_err(|_| ErrorDefinirPresupuesto::LimiteInvalido)?;

        if monto.cantidad() <= Decimal::ZERO {
            return Err(ErrorDefinirPresupuesto::LimiteInvalido);
        }

        // Por defecto, el aviso se activa al alcanzar el 80%.
        let umbral_texto = solicitud.umbral.as_deref().unwrap_or("0.8").trim();

        // Aceptamos únicamente proporciones decimales:
        // 0.8 significa 80%, no el número 80.
        let formato_valido = umbral_texto
            .split_once('.')
            .is_some_and(|(entero, fraccion)| {
                entero == "0"
                    && !fraccion.is_empty()
                    && fraccion.bytes().all(|b| b.is_ascii_digit())
            });

        if !formato_valido {
            return Err(ErrorDefinirPresupuesto::UmbralInvalido);
        }

        let umbral = umbral_texto
            .parse::<Decimal>()
            .map_err(|_| ErrorDefinirPresupuesto::UmbralInvalido)?;

        let minimo = Decimal::new(1, 2); // 0.01 = 1 %
        let maximo = Decimal::new(99, 2); // 0.99 = 99 %

        if umbral < minimo || umbral > maximo {
            return Err(ErrorDefinirPresupuesto::UmbralInvalido);
        }

        // Fecha local inyectada: facilita las pruebas.
        let hoy = self.reloj.hoy();

        let fecha_actual = NaiveDate::parse_from_str(&hoy, "%Y-%m-%d")
            .map_err(|_| ErrorDefinirPresupuesto::MesInvalido)?;

        let mes_actual = fecha_actual.format("%Y-%m").to_string();

        let desde_mes = solicitud.desde_mes.unwrap_or_else(|| mes_actual.clone());

        let mes_valido = desde_mes.len() == 7
            && desde_mes.as_bytes()[4] == b'-'
            && NaiveDate::parse_from_str(&format!("{desde_mes}-01"), "%Y-%m-%d").is_ok();

        if !mes_valido {
            return Err(ErrorDefinirPresupuesto::MesInvalido);
        }

        if desde_mes < mes_actual {
            return Err(ErrorDefinirPresupuesto::MesPasado);
        }

        let datos = PresupuestoDefinido {
            categoria_id: categoria.id.clone(),
            limite: monto.cantidad().to_string(),
            moneda: codigo_moneda,
            umbral: umbral.normalize().to_string(),
            desde_mes,
        };

        // Cada definición es un evento nuevo.
        // Nunca reemplazamos el evento anterior.
        let evento = EventoLibro {
            id: self.generador_ids.generar(),
            momento: self.reloj.ahora(),
            dispositivo_origen: self.dispositivo.obtener(),
            datos: DatosEvento::PresupuestoDefinido(datos.clone()),
        };

        self.almacen
            .guardar(evento)
            .map_err(ErrorDefinirPresupuesto::Almacen)?;

        Ok(datos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fakes::{
        AlmacenEventosMemoria, GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso,
    };
    use dominio::libro::MonedaBaseCambiada;

    #[test]
    fn define_presupuesto_en_moneda_base_con_umbral_por_defecto() {
        let mut almacen = AlmacenEventosMemoria::nuevo();

        // El usuario seleccionó VES como moneda base.
        almacen
            .guardar(EventoLibro {
                id: "evento-base".to_string(),
                momento: "2026-12-01T10:00:00Z".to_string(),
                dispositivo_origen: "laptop".to_string(),
                datos: DatosEvento::MonedaBaseCambiada(MonedaBaseCambiada {
                    codigo: "VES".to_string(),
                }),
            })
            .unwrap();

        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec!["evento-presupuesto".to_string()]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let resultado = DefinirPresupuesto::nuevo(&mut almacen, &reloj, &ids, &dispositivo)
            .ejecutar(SolicitudDefinirPresupuesto {
                categoria_id: "cat-alimentacion".to_string(),
                limite: "60000".to_string(),
                umbral: None,
                desde_mes: None,
            })
            .unwrap();

        assert_eq!(resultado.limite, "60000.00");
        assert_eq!(resultado.moneda, "VES");
        assert_eq!(resultado.umbral, "0.8");
        assert_eq!(resultado.desde_mes, "2026-12");

        assert!(almacen.listar().unwrap().iter().any(|e| {
            matches!(
                &e.datos,
                DatosEvento::PresupuestoDefinido(d)
                    if d.categoria_id == "cat-alimentacion"
            )
        }));
    }

    #[test]
    fn rechaza_presupuestos_invalidos_sin_guardar_eventos() {
        let mut almacen = AlmacenEventosMemoria::nuevo();
        let reloj = RelojFalso::nuevo("2026-12-03T10:00:00Z");
        let ids = GeneradorIdsFalso::nuevo(vec![]);
        let dispositivo = IdentificadorDispositivoFalso::nuevo("laptop");

        let mut caso = DefinirPresupuesto::nuevo(&mut almacen, &reloj, &ids, &dispositivo);

        let error = caso
            .ejecutar(SolicitudDefinirPresupuesto {
                categoria_id: "cat-alimentacion".to_string(),
                limite: "0".to_string(),
                umbral: None,
                desde_mes: None,
            })
            .unwrap_err();

        assert!(matches!(error, ErrorDefinirPresupuesto::LimiteInvalido));

        let error = caso
            .ejecutar(SolicitudDefinirPresupuesto {
                categoria_id: "cat-alimentacion".to_string(),
                limite: "100".to_string(),
                umbral: Some("1.5".to_string()),
                desde_mes: None,
            })
            .unwrap_err();

        assert!(matches!(error, ErrorDefinirPresupuesto::UmbralInvalido));

        let error = caso
            .ejecutar(SolicitudDefinirPresupuesto {
                categoria_id: "cat-alimentacion".to_string(),
                limite: "100".to_string(),
                umbral: None,
                desde_mes: Some("2026-11".to_string()),
            })
            .unwrap_err();

        assert!(matches!(error, ErrorDefinirPresupuesto::MesPasado));

        let error = caso
            .ejecutar(SolicitudDefinirPresupuesto {
                categoria_id: "cat-salario".to_string(),
                limite: "100".to_string(),
                umbral: None,
                desde_mes: None,
            })
            .unwrap_err();

        assert!(matches!(error, ErrorDefinirPresupuesto::CategoriaNoEsGasto));

        assert!(almacen.listar().unwrap().is_empty());
    }

    #[test]
    fn valida_limites_del_umbral() {
        let minimo = Decimal::new(1, 2);
        let maximo = Decimal::new(99, 2);

        for valor in ["0.005", "0.999", "0", "1"] {
            let umbral = valor.parse::<Decimal>().unwrap();
            assert!(umbral < minimo || umbral > maximo);
        }

        for valor in ["0.01", "0.8", "0.99"] {
            let umbral = valor.parse::<Decimal>().unwrap();
            assert!(umbral >= minimo && umbral <= maximo);
        }
    }
}
