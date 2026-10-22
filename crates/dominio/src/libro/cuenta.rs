use crate::cambio::{Moneda, Monto};

use super::{CuentaCreada, ErrorCuenta, TipoCuenta};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IdCuenta(String);

impl IdCuenta {
    pub fn nuevo(valor: &str) -> IdCuenta {
        IdCuenta(valor.to_string())
    }

    pub fn valor(&self) -> &str {
        &self.0
    }
}

/// Cuenta del libro. La moneda se fija al crearla y no cambia (INV-18):
/// no hay ninguna operacion para cambiarla.
///
/// ```
/// use dominio::cambio::catalogo_de_fabrica;
/// use dominio::libro::{Cuenta, IdCuenta, TipoCuenta};
///
/// let catalogo = catalogo_de_fabrica();
/// let cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banesco", TipoCuenta::Banco, &catalogo[0], "100").unwrap();
/// assert_eq!(cuenta.moneda().codigo(), "VES");
/// ```
///
/// No compila cambiarla desde `moneda()`:
///
/// ```compile_fail
/// use dominio::cambio::catalogo_de_fabrica;
/// use dominio::libro::{Cuenta, IdCuenta, TipoCuenta};
///
/// let catalogo = catalogo_de_fabrica();
/// let mut cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banesco", TipoCuenta::Banco, &catalogo[0], "100").unwrap();
/// *cuenta.moneda() = catalogo[1].clone();
/// ```
///
/// Ni reemplazando el saldo inicial por un monto en otra moneda:
///
/// ```compile_fail
/// use dominio::cambio::{Monto, catalogo_de_fabrica};
/// use dominio::libro::{Cuenta, IdCuenta, TipoCuenta};
///
/// let catalogo = catalogo_de_fabrica();
/// let mut cuenta = Cuenta::crear(IdCuenta::nuevo("c-1"), "Banesco", TipoCuenta::Banco, &catalogo[0], "100").unwrap();
/// cuenta.saldo_inicial = Monto::cero(&catalogo[1]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cuenta {
    id: IdCuenta,
    nombre: String,
    tipo: TipoCuenta,
    // La moneda de la cuenta es la de este monto; no se guarda aparte.
    saldo_inicial: Monto,
}

impl Cuenta {
    /// Valida y crea la cuenta. El saldo inicial va como texto ("10.00") y
    /// puede ser cero, pero no negativo (un saldo negativo solo puede surgir
    /// después, por un gasto que deje la cuenta en deuda — eso es aparte).
    /// El nombre repetido lo revisa el caso de uso con `tiene_nombre`.
    pub fn crear(
        id: IdCuenta,
        nombre: &str,
        tipo: TipoCuenta,
        moneda: &Moneda,
        saldo_inicial: &str,
    ) -> Result<Cuenta, ErrorCuenta> {
        let nombre = nombre.trim();
        if nombre.is_empty() {
            return Err(ErrorCuenta::NombreVacio);
        }
        let saldo_inicial =
            Monto::desde_texto(saldo_inicial, moneda).map_err(ErrorCuenta::SaldoInicialInvalido)?;
        if saldo_inicial.cantidad().is_sign_negative() {
            return Err(ErrorCuenta::SaldoInicialNegativo);
        }

        Ok(Cuenta {
            id,
            nombre: nombre.to_string(),
            tipo,
            saldo_inicial,
        })
    }

    /// Reconstruye la cuenta desde su evento. No revalida el nombre: el
    /// evento ya ocurrio.
    pub fn desde_evento(evento: &CuentaCreada, catalogo: &[Moneda]) -> Result<Cuenta, ErrorCuenta> {
        let moneda = buscar_moneda(catalogo, &evento.moneda)?;
        let saldo_inicial = Monto::desde_texto(&evento.saldo_inicial, &moneda)
            .map_err(ErrorCuenta::SaldoInicialInvalido)?;

        Ok(Cuenta {
            id: IdCuenta::nuevo(&evento.cuenta_id),
            nombre: evento.nombre.clone(),
            tipo: evento.tipo,
            saldo_inicial,
        })
    }

    pub fn evento_creacion(&self) -> CuentaCreada {
        CuentaCreada {
            cuenta_id: self.id.valor().to_string(),
            nombre: self.nombre.clone(),
            tipo: self.tipo,
            moneda: self.moneda().codigo().to_string(),
            saldo_inicial: self.saldo_inicial.cantidad().to_string(),
        }
    }

    pub fn id(&self) -> &IdCuenta {
        &self.id
    }

    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    pub fn tipo(&self) -> TipoCuenta {
        self.tipo
    }

    pub fn moneda(&self) -> &Moneda {
        self.saldo_inicial.moneda()
    }

    pub fn saldo_inicial(&self) -> &Monto {
        &self.saldo_inicial
    }

    /// Solo el saldo inicial. El saldo con movimientos lo da `calcular_saldo`.
    pub fn saldo(&self) -> Monto {
        self.saldo_inicial.clone()
    }

    /// Compara sin distinguir mayusculas ni espacios alrededor.
    pub fn tiene_nombre(&self, nombre: &str) -> bool {
        self.nombre.to_lowercase() == nombre.trim().to_lowercase()
    }
}

/// Busca una moneda por codigo, sin distinguir mayusculas.
pub fn buscar_moneda(catalogo: &[Moneda], codigo: &str) -> Result<Moneda, ErrorCuenta> {
    let buscado = codigo.trim().to_uppercase();
    catalogo
        .iter()
        .find(|moneda| moneda.codigo() == buscado)
        .cloned()
        .ok_or_else(|| ErrorCuenta::MonedaDesconocida {
            codigo: codigo.to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cambio::{ErrorMonto, catalogo_de_fabrica};

    fn usd() -> Moneda {
        buscar_moneda(&catalogo_de_fabrica(), "USD").unwrap()
    }

    fn crear(nombre: &str, saldo_inicial: &str) -> Result<Cuenta, ErrorCuenta> {
        Cuenta::crear(
            IdCuenta::nuevo("c-1"),
            nombre,
            TipoCuenta::Efectivo,
            &usd(),
            saldo_inicial,
        )
    }

    #[test]
    fn crea_una_cuenta_valida() {
        let cuenta = crear("  Efectivo  ", "10").unwrap();

        assert_eq!(cuenta.id().valor(), "c-1");
        assert_eq!(cuenta.nombre(), "Efectivo");
        assert_eq!(cuenta.tipo(), TipoCuenta::Efectivo);
        assert_eq!(cuenta.moneda(), &usd());
        assert_eq!(cuenta.saldo().cantidad().to_string(), "10.00");
    }

    #[test]
    fn rechaza_un_nombre_vacio() {
        for nombre in ["", "   "] {
            let error = crear(nombre, "10").unwrap_err();

            assert_eq!(error, ErrorCuenta::NombreVacio);
            assert_eq!(error.campo(), "nombre");
        }
    }

    #[test]
    fn rechaza_un_saldo_que_no_es_cantidad() {
        let error = crear("Efectivo", "diez").unwrap_err();

        assert_eq!(error.campo(), "saldo_inicial");
        assert_eq!(error.to_string(), "«diez» no es una cantidad válida.");
    }

    #[test]
    fn rechaza_un_saldo_con_decimales_de_mas() {
        let error = crear("Efectivo", "10.005").unwrap_err();

        assert_eq!(
            error,
            ErrorCuenta::SaldoInicialInvalido(ErrorMonto::DemasiadosDecimales {
                moneda: "USD".to_string(),
                maximo: 2,
            })
        );
        assert_eq!(error.campo(), "saldo_inicial");
    }

    #[test]
    fn acepta_cero_y_rechaza_saldo_inicial_negativo() {
        assert_eq!(
            crear("A", "0").unwrap().saldo().cantidad().to_string(),
            "0.00"
        );

        let error = crear("B", "-50.25").unwrap_err();

        assert_eq!(error, ErrorCuenta::SaldoInicialNegativo);
        assert_eq!(error.campo(), "saldo_inicial");
    }

    #[test]
    fn tiene_nombre_no_distingue_mayusculas() {
        let cuenta = crear("Banco Mercantil", "0").unwrap();

        assert!(cuenta.tiene_nombre("banco mercantil"));
        assert!(cuenta.tiene_nombre("  BANCO MERCANTIL "));
        assert!(!cuenta.tiene_nombre("Banco"));
    }

    #[test]
    fn busca_monedas_sin_distinguir_mayusculas() {
        assert_eq!(buscar_moneda(&catalogo_de_fabrica(), " usd "), Ok(usd()));
    }

    #[test]
    fn rechaza_una_moneda_que_no_esta_en_el_catalogo() {
        let error = buscar_moneda(&catalogo_de_fabrica(), "XYZ").unwrap_err();

        assert_eq!(
            error,
            ErrorCuenta::MonedaDesconocida {
                codigo: "XYZ".to_string()
            }
        );
        assert_eq!(error.campo(), "moneda");
    }

    #[test]
    fn el_evento_reconstruye_la_misma_cuenta() {
        let cuenta = crear("Efectivo", "1250.5").unwrap();

        let evento = cuenta.evento_creacion();
        let reconstruida = Cuenta::desde_evento(&evento, &catalogo_de_fabrica()).unwrap();

        assert_eq!(evento.saldo_inicial, "1250.50");
        assert_eq!(reconstruida, cuenta);
    }

    #[test]
    fn no_reconstruye_si_la_moneda_del_evento_no_existe() {
        let mut evento = crear("Efectivo", "10").unwrap().evento_creacion();
        evento.moneda = "XYZ".to_string();

        assert_eq!(
            Cuenta::desde_evento(&evento, &catalogo_de_fabrica())
                .unwrap_err()
                .campo(),
            "moneda"
        );
    }
}
