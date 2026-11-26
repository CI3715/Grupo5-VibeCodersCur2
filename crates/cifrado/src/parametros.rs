/// Costo de Argon2id. Va en la cabecera para poder cambiarlo sin romper archivos viejos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParametrosKdf {
    pub(crate) memoria_kib: u32,
    pub(crate) iteraciones: u32,
    pub(crate) paralelismo: u32,
}

// Topes al leer: un archivo manipulado no debe pedir memoria o tiempo desmedidos
const MEMORIA_MAXIMA_KIB: u32 = 1024 * 1024;
const ITERACIONES_MAXIMAS: u32 = 10;
const PARALELISMO_MAXIMO: u32 = 4;

impl ParametrosKdf {
    /// Los de produccion (ver ADR 0003).
    pub const RECOMENDADOS: Self = Self {
        memoria_kib: 64 * 1024,
        iteraciones: 3,
        paralelismo: 1,
    };

    /// `None` si quedan fuera de los rangos aceptados.
    pub fn nuevos(memoria_kib: u32, iteraciones: u32, paralelismo: u32) -> Option<Self> {
        let valido = (1..=PARALELISMO_MAXIMO).contains(&paralelismo)
            && (1..=ITERACIONES_MAXIMAS).contains(&iteraciones)
            && (8 * paralelismo..=MEMORIA_MAXIMA_KIB).contains(&memoria_kib);
        valido.then_some(Self {
            memoria_kib,
            iteraciones,
            paralelismo,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_recomendados_estan_dentro_de_los_rangos() {
        let r = ParametrosKdf::RECOMENDADOS;
        assert_eq!(
            ParametrosKdf::nuevos(r.memoria_kib, r.iteraciones, r.paralelismo),
            Some(r)
        );
    }

    #[test]
    fn rechaza_valores_fuera_de_rango() {
        assert!(ParametrosKdf::nuevos(8, 1, 1).is_some());
        assert!(ParametrosKdf::nuevos(7, 1, 1).is_none());
        assert!(ParametrosKdf::nuevos(15, 1, 2).is_none());
        assert!(ParametrosKdf::nuevos(MEMORIA_MAXIMA_KIB + 1, 1, 1).is_none());
        assert!(ParametrosKdf::nuevos(8, 0, 1).is_none());
        assert!(ParametrosKdf::nuevos(8, ITERACIONES_MAXIMAS + 1, 1).is_none());
        assert!(ParametrosKdf::nuevos(8, 1, 0).is_none());
        assert!(ParametrosKdf::nuevos(64, 1, PARALELISMO_MAXIMO + 1).is_none());
    }
}
