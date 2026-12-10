//! Construye, en memoria, un libro de demostración con datos variados para
//! la Entrega 10: varios meses, varias monedas y un mes con una tasa
//! faltante a propósito. Lo usa `examples/generar_demo.rs` para escribir
//! las copias de respaldo (cifrada y sin cifrar) con el código real de
//! exportación (`crate::commands::libro::exportar`) y lo usan las pruebas
//! de este módulo para verificar que el resultado se puede reimportar.
//!
//! Las cantidades y categorías se eligen con un generador pseudoaleatorio
//! de semilla fija (no `rand`, para no agregar una dependencia nueva solo
//! para esto): mismos parámetros, mismo escenario. Las fechas de negocio
//! sí son relativas a "hoy" (como pide la Entrega 10: "14 meses hacia
//! atrás desde hoy"); lo reproducible es el patrón de datos, no el
//! calendario exacto.

use chrono::{Datelike, Months, NaiveDate, Utc};

use aplicacion::casos_uso::{
    CambiarMonedaBase, CorregirMovimiento, CrearCategoria, CrearCuenta, DefinirPresupuesto,
    RegistrarMovimiento, RegistrarTasa, SolicitudCorregirMovimiento, SolicitudCrearCategoria,
    SolicitudCrearCuenta, SolicitudDefinirPresupuesto, SolicitudRegistrarMovimiento,
    SolicitudRegistrarTasa,
};
use aplicacion::fakes::{GeneradorIdsFalso, IdentificadorDispositivoFalso, RelojFalso};
use infraestructura::sqlite_eventos::AlmacenEventosSqlite;

/// Mes de la ventana (contando desde el más antiguo, 1-based) en el que
/// deliberadamente no se registra la tasa EUR→VES, para que los informes
/// deban marcarlo como "tasa faltante". Debe ser <= `MESES_ATRAS`.
///
/// Es el primero porque una tasa sigue vigente hasta que llega otra: si
/// faltara en un mes del medio, ese mes usaría la del mes anterior y no
/// habría nada que marcar.
const MES_SIN_TASA_EUR_NUMERO: u32 = 1;

/// Cantidad de identificadores a preparar: generoso a propósito, sobra
/// antes que faltar (`GeneradorIdsFalso` entra en panic si se queda sin
/// identificadores configurados).
const CANTIDAD_IDS: u32 = 5_000;

/// Resumen de lo que se generó, para que `examples/generar_demo.rs` lo
/// imprima y quien lo lea sepa exactamente qué esperar al importar.
#[derive(Debug, Clone)]
pub struct ResumenDemo {
    pub meses_cubiertos: Vec<String>,
    pub mes_sin_tasa_eur: String,
    pub cuenta_eur_id: String,
}

struct GeneradorAleatorio {
    estado: u64,
}

impl GeneradorAleatorio {
    fn nuevo(semilla: u64) -> Self {
        Self { estado: semilla }
    }

    /// PCG/LCG de 64 bits: suficiente para elegir montos y notas de forma
    /// determinista, no se usa con fines criptográficos.
    fn siguiente(&mut self) -> u64 {
        self.estado = self
            .estado
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.estado
    }

    /// Entero en `[desde, hasta]` (ambos extremos incluidos).
    fn entre(&mut self, desde: i64, hasta: i64) -> i64 {
        let rango = (hasta - desde + 1) as u64;
        desde + (self.siguiente() % rango) as i64
    }

    fn elegir<'a, T>(&mut self, opciones: &'a [T]) -> &'a T {
        let indice = (self.siguiente() as usize) % opciones.len();
        &opciones[indice]
    }
}

fn monto(rng: &mut GeneradorAleatorio, desde_centavos: i64, hasta_centavos: i64) -> String {
    let centavos = rng.entre(desde_centavos, hasta_centavos);
    format!("{}.{:02}", centavos / 100, centavos % 100)
}

fn fecha_de_dia(mes: NaiveDate, dia: u32) -> String {
    NaiveDate::from_ymd_opt(mes.year(), mes.month(), dia)
        .expect("día válido: siempre <= 28")
        .format("%Y-%m-%d")
        .to_string()
}

const NOTAS_MERCADO: [&str; 3] = [
    "Compra semanal en el mercado",
    "Mercado del fin de semana",
    "Verduras y carnes",
];
const NOTAS_RESTAURANTES: [&str; 3] = [
    "Cena con la familia",
    "Almuerzo de fin de semana",
    "Cena de cumpleaños",
];
const NOTAS_DELIVERY: [&str; 2] = ["Pedido a domicilio", "Delivery de comida rápida"];
const NOTAS_TRANSPORTE: [&str; 3] = [
    "Pasaje de transporte público",
    "Gasolina del mes",
    "Viaje por la app de transporte",
];
const NOTAS_SALUD: [&str; 2] = ["Consulta médica", "Medicinas de la farmacia"];
const NOTAS_SERVICIOS: [&str; 3] = ["Pago de electricidad", "Internet del mes", "Pago de agua"];
const NOTAS_ENTRETENIMIENTO: [&str; 3] = [
    "Suscripción de streaming",
    "Entradas al cine",
    "Salida al cine",
];
const NOTAS_EUR: [&str; 2] = [
    "Suscripción internacional",
    "Compra en tienda europea en línea",
];
const NOTAS_SALARIO: [&str; 2] = ["Salario mensual", "Pago de nómina"];

/// Construye el libro de demostración completo y devuelve el almacén ya
/// poblado junto con un resumen de lo que contiene.
///
/// `meses_atras` debe ser >= `MES_SIN_TASA_EUR_NUMERO` para que el mes sin
/// tasa EUR exista dentro de la ventana generada.
pub fn construir_libro_demo(semilla: u64, meses_atras: u32) -> (AlmacenEventosSqlite, ResumenDemo) {
    assert!(
        meses_atras >= MES_SIN_TASA_EUR_NUMERO,
        "meses_atras debe cubrir al menos el mes {MES_SIN_TASA_EUR_NUMERO}"
    );

    let mut almacen = AlmacenEventosSqlite::en_memoria().expect("almacén en memoria");

    let hoy = Utc::now().date_naive();
    let reloj = RelojFalso::nuevo(format!("{}T12:00:00Z", hoy.format("%Y-%m-%d")));
    let inicio = hoy
        .checked_sub_months(Months::new(meses_atras))
        .expect("fecha de inicio calculable");
    // La moneda base, las cuentas y las categorías se registran el día antes
    // del primer mes, como haría alguien que empieza a usar la app ese día.
    // Si se registraran "hoy", el patrimonio de los meses pasados no las
    // contaría: una cuenta solo existe desde que se creó.
    let dia_antes_del_inicio = inicio.pred_opt().expect("día anterior al inicio");
    let reloj_inicio = RelojFalso::nuevo(format!(
        "{}T12:00:00Z",
        dia_antes_del_inicio.format("%Y-%m-%d")
    ));
    let dispositivo = IdentificadorDispositivoFalso::nuevo("dispositivo-demo");
    let ids: Vec<String> = (1..=CANTIDAD_IDS).map(|i| format!("demo-{i:06}")).collect();
    let generador_ids = GeneradorIdsFalso::nuevo(ids);
    let mut rng = GeneradorAleatorio::nuevo(semilla);

    CambiarMonedaBase::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
        .ejecutar("VES")
        .expect("cambiar la moneda base a VES");

    let cuenta_efectivo_ves =
        CrearCuenta::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
            .ejecutar(SolicitudCrearCuenta {
                nombre: "Efectivo VES".to_string(),
                tipo: "efectivo".to_string(),
                moneda: "VES".to_string(),
                saldo_inicial: "30000.00".to_string(),
            })
            .expect("crear cuenta Efectivo VES");

    let cuenta_banco_ves =
        CrearCuenta::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
            .ejecutar(SolicitudCrearCuenta {
                nombre: "Banco VES".to_string(),
                tipo: "banco".to_string(),
                moneda: "VES".to_string(),
                saldo_inicial: "20000.00".to_string(),
            })
            .expect("crear cuenta Banco VES");

    let cuenta_usd = CrearCuenta::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
        .ejecutar(SolicitudCrearCuenta {
            nombre: "Ahorros USD".to_string(),
            tipo: "banco".to_string(),
            moneda: "USD".to_string(),
            saldo_inicial: "500.00".to_string(),
        })
        .expect("crear cuenta Ahorros USD");

    let cuenta_usdt = CrearCuenta::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
        .ejecutar(SolicitudCrearCuenta {
            nombre: "Billetera USDT".to_string(),
            tipo: "billetera".to_string(),
            moneda: "USDT".to_string(),
            saldo_inicial: "800.00".to_string(),
        })
        .expect("crear cuenta Billetera USDT");

    let cuenta_eur = CrearCuenta::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
        .ejecutar(SolicitudCrearCuenta {
            nombre: "Ahorros EUR".to_string(),
            tipo: "banco".to_string(),
            moneda: "EUR".to_string(),
            saldo_inicial: "1000.00".to_string(),
        })
        .expect("crear cuenta Ahorros EUR");

    // Subcategorías de Alimentación (la categoría padre ya existe "de
    // fábrica" como "cat-alimentacion", igual que Transporte, Salud,
    // Servicios y Entretenimiento: no hace falta crearlas).
    let cat_mercado =
        CrearCategoria::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Mercado".to_string(),
                tipo: "gasto".to_string(),
                padre_id: Some("cat-alimentacion".to_string()),
            })
            .expect("crear subcategoría Mercado");

    let cat_restaurantes =
        CrearCategoria::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Restaurantes".to_string(),
                tipo: "gasto".to_string(),
                padre_id: Some("cat-alimentacion".to_string()),
            })
            .expect("crear subcategoría Restaurantes");

    let cat_delivery =
        CrearCategoria::nuevo(&mut almacen, &reloj_inicio, &generador_ids, &dispositivo)
            .ejecutar(SolicitudCrearCategoria {
                nombre: "Delivery".to_string(),
                tipo: "gasto".to_string(),
                padre_id: Some("cat-alimentacion".to_string()),
            })
            .expect("crear subcategoría Delivery");

    // Presupuesto de Alimentación: desde el mes actual (no se puede definir
    // retroactivo para un mes ya pasado), con límite y umbral.
    let mes_actual = format!("{:04}-{:02}", hoy.year(), hoy.month());
    DefinirPresupuesto::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
        .ejecutar(SolicitudDefinirPresupuesto {
            categoria_id: "cat-alimentacion".to_string(),
            limite: "2000.00".to_string(),
            umbral: Some("0.8".to_string()),
            desde_mes: Some(mes_actual),
        })
        .expect("definir presupuesto de Alimentación");

    let mut meses_cubiertos = Vec::new();
    let mut mes_sin_tasa_eur = String::new();
    let mut movimientos_mercado_por_mes: Vec<String> = Vec::new();

    for indice in 0..meses_atras {
        let numero_mes = indice + 1; // 1-based, el más antiguo es el 1.
        let mes = inicio
            .checked_add_months(Months::new(indice))
            .expect("fecha de mes calculable");
        let anio_mes = format!("{:04}-{:02}", mes.year(), mes.month());
        meses_cubiertos.push(anio_mes.clone());
        let fecha_tasa = fecha_de_dia(mes, 1);

        // Tasas: USD y USDT todos los meses, subiendo de forma creíble.
        // EUR, todos los meses excepto el designado (queda sin tasa).
        let factor = 1.03_f64.powi(indice as i32);
        let valor_usd = 36.50 * factor;
        let valor_usdt = valor_usd * 1.002;
        let valor_eur = 39.00 * factor;

        RegistrarTasa::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarTasa {
                origen: "USD".to_string(),
                destino: "VES".to_string(),
                valor: format!("{valor_usd:.2}"),
                fecha: fecha_tasa.clone(),
                fuente: "BCV".to_string(),
            })
            .expect("registrar tasa USD->VES");

        RegistrarTasa::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarTasa {
                origen: "USDT".to_string(),
                destino: "VES".to_string(),
                valor: format!("{valor_usdt:.2}"),
                fecha: fecha_tasa.clone(),
                fuente: "Binance".to_string(),
            })
            .expect("registrar tasa USDT->VES");

        if numero_mes == MES_SIN_TASA_EUR_NUMERO {
            mes_sin_tasa_eur = anio_mes.clone();
        } else {
            RegistrarTasa::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
                .ejecutar(SolicitudRegistrarTasa {
                    origen: "EUR".to_string(),
                    destino: "VES".to_string(),
                    valor: format!("{valor_eur:.2}"),
                    fecha: fecha_tasa,
                    fuente: "BCV".to_string(),
                })
                .expect("registrar tasa EUR->VES");
        }

        // Ingreso: salario del mes.
        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_banco_ves.id().valor().to_string(),
                tipo: "ingreso".to_string(),
                monto: monto(&mut rng, 1_500_000, 2_500_000),
                fecha: fecha_de_dia(mes, 5),
                categoria_id: "cat-salario".to_string(),
                nota: Some(rng.elegir(&NOTAS_SALARIO).to_string()),
            })
            .expect("registrar salario");

        // Gastos de Alimentación (subcategorías).
        let resultado_mercado =
            RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
                .ejecutar(SolicitudRegistrarMovimiento {
                    cuenta_id: cuenta_efectivo_ves.id().valor().to_string(),
                    tipo: "gasto".to_string(),
                    monto: monto(&mut rng, 30_000, 90_000),
                    fecha: fecha_de_dia(mes, 8),
                    categoria_id: cat_mercado.id().valor().to_string(),
                    nota: Some(rng.elegir(&NOTAS_MERCADO).to_string()),
                })
                .expect("registrar gasto de Mercado");
        movimientos_mercado_por_mes.push(resultado_mercado.movimiento.id().valor().to_string());

        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_banco_ves.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 20_000, 60_000),
                fecha: fecha_de_dia(mes, 12),
                categoria_id: cat_restaurantes.id().valor().to_string(),
                nota: Some(rng.elegir(&NOTAS_RESTAURANTES).to_string()),
            })
            .expect("registrar gasto de Restaurantes");

        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_efectivo_ves.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 15_000, 40_000),
                fecha: fecha_de_dia(mes, 16),
                categoria_id: cat_delivery.id().valor().to_string(),
                nota: Some(rng.elegir(&NOTAS_DELIVERY).to_string()),
            })
            .expect("registrar gasto de Delivery");

        // Transporte, Salud, Servicios, Entretenimiento (categorías "de
        // fábrica").
        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_efectivo_ves.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 10_000, 30_000),
                fecha: fecha_de_dia(mes, 10),
                categoria_id: "cat-transporte".to_string(),
                nota: Some(rng.elegir(&NOTAS_TRANSPORTE).to_string()),
            })
            .expect("registrar gasto de Transporte");

        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_banco_ves.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 20_000, 150_000),
                fecha: fecha_de_dia(mes, 18),
                categoria_id: "cat-salud".to_string(),
                nota: Some(rng.elegir(&NOTAS_SALUD).to_string()),
            })
            .expect("registrar gasto de Salud");

        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_banco_ves.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 50_000, 120_000),
                fecha: fecha_de_dia(mes, 20),
                categoria_id: "cat-servicios".to_string(),
                nota: Some(rng.elegir(&NOTAS_SERVICIOS).to_string()),
            })
            .expect("registrar gasto de Servicios");

        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_usd.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 1_000, 5_000),
                fecha: fecha_de_dia(mes, 22),
                categoria_id: "cat-entretenimiento".to_string(),
                nota: Some(rng.elegir(&NOTAS_ENTRETENIMIENTO).to_string()),
            })
            .expect("registrar gasto de Entretenimiento en USD");

        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_usdt.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 1_000, 4_000),
                fecha: fecha_de_dia(mes, 24),
                categoria_id: "cat-servicios".to_string(),
                nota: Some("Pago de servicio en USDT".to_string()),
            })
            .expect("registrar gasto en USDT");

        // Cuenta EUR: movimiento todos los meses (incluido, sin falta, el
        // mes sin tasa EUR->VES: así el informe de ese mes tiene algo que
        // marcar como "no se pudo convertir").
        RegistrarMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
            .ejecutar(SolicitudRegistrarMovimiento {
                cuenta_id: cuenta_eur.id().valor().to_string(),
                tipo: "gasto".to_string(),
                monto: monto(&mut rng, 1_500, 6_000),
                fecha: fecha_de_dia(mes, 14),
                categoria_id: "cat-servicios".to_string(),
                nota: Some(rng.elegir(&NOTAS_EUR).to_string()),
            })
            .expect("registrar gasto en EUR");

        // Un ajuste cada 4 meses, sobre el gasto de Mercado de ese mes.
        if numero_mes % 4 == 0 {
            let movimiento_id = movimientos_mercado_por_mes
                .last()
                .expect("hay al menos un movimiento de Mercado este mes")
                .clone();
            CorregirMovimiento::nuevo(&mut almacen, &reloj, &generador_ids, &dispositivo)
                .ejecutar(SolicitudCorregirMovimiento {
                    movimiento_id,
                    monto_correcto: monto(&mut rng, 35_000, 95_000),
                })
                .expect("corregir gasto de Mercado");
        }
    }

    let resumen = ResumenDemo {
        meses_cubiertos,
        mes_sin_tasa_eur,
        cuenta_eur_id: cuenta_eur.id().valor().to_string(),
    };

    (almacen, resumen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::libro::{exportar, nucleo::importar_texto};
    use cifrado::ParametrosKdf;

    const SEMILLA_PRUEBA: u64 = 12345;
    const MESES_PRUEBA: u32 = 14;

    fn parametros_de_prueba() -> ParametrosKdf {
        // No se usan para una exportación sin cifrar (ver exportar()), pero
        // la firma los exige: unos baratos alcanzan para la prueba.
        ParametrosKdf::nuevos(8, 1, 1).expect("parámetros de KDF válidos")
    }

    #[test]
    fn el_patrimonio_de_los_meses_pasados_incluye_las_cuentas() {
        use aplicacion::casos_uso::ConsultarPatrimonio;

        let (almacen, resumen) = construir_libro_demo(SEMILLA_PRUEBA, MESES_PRUEBA);
        let primero = format!("{}-01", resumen.meses_cubiertos[0]);
        let ultimo_mes = resumen.meses_cubiertos.last().expect("hay meses");
        let ultimo = NaiveDate::parse_from_str(&format!("{ultimo_mes}-01"), "%Y-%m-%d")
            .expect("mes válido")
            .checked_add_months(Months::new(1))
            .and_then(|d| d.pred_opt())
            .expect("fin de mes")
            .format("%Y-%m-%d")
            .to_string();
        let hoy = Utc::now().date_naive();
        let reloj = RelojFalso::nuevo(format!("{}T12:00:00Z", hoy.format("%Y-%m-%d")));

        let informe = ConsultarPatrimonio::nuevo(&almacen, &reloj)
            .ejecutar_rango(&primero, &ultimo, None)
            .expect("informe de patrimonio");

        assert_eq!(informe.composicion.len(), 5, "las cinco cuentas al cierre");
        assert_eq!(informe.evolucion.len(), resumen.meses_cubiertos.len());
        for mes in &informe.evolucion {
            if mes.mes == resumen.mes_sin_tasa_eur {
                assert!(
                    mes.total.is_none(),
                    "{}: sin tasa EUR no hay total",
                    mes.mes
                );
                assert!(
                    mes.faltante.is_some(),
                    "{}: debe decir qué tasa falta",
                    mes.mes
                );
            } else {
                let total = mes.total.as_deref().expect("mes con total");
                assert_ne!(
                    total, "0.00",
                    "{}: el patrimonio no puede ser cero",
                    mes.mes
                );
            }
        }
    }

    #[test]
    fn la_copia_sin_cifrar_se_reimporta_sin_rechazos() {
        let (almacen, resumen) = construir_libro_demo(SEMILLA_PRUEBA, MESES_PRUEBA);

        let directorio = tempfile::tempdir().expect("directorio temporal");
        let ruta = directorio.path().join("demo-sin-cifrar.jsonl");
        let dto = exportar(&almacen, &ruta, false, None, &parametros_de_prueba())
            .expect("exportar sin cifrar");

        let texto = std::fs::read_to_string(&ruta).expect("leer el archivo exportado");
        let mut destino = AlmacenEventosSqlite::en_memoria().expect("almacén destino en memoria");
        let informe = importar_texto(&mut destino, &texto).expect("importar la copia generada");

        assert!(
            informe.rechazados.is_empty(),
            "no debería haber eventos rechazados: {:?}",
            informe.rechazados
        );
        assert_eq!(informe.nuevos, dto.eventos);

        let meses_distintos: std::collections::BTreeSet<_> =
            resumen.meses_cubiertos.iter().collect();
        assert!(
            meses_distintos.len() >= 12,
            "se esperaban al menos 12 meses distintos, hubo {}",
            meses_distintos.len()
        );
        assert!(resumen.meses_cubiertos.contains(&resumen.mes_sin_tasa_eur));
    }

    #[test]
    fn importar_la_misma_copia_dos_veces_no_duplica() {
        let (almacen, _resumen) = construir_libro_demo(SEMILLA_PRUEBA, MESES_PRUEBA);

        let directorio = tempfile::tempdir().expect("directorio temporal");
        let ruta = directorio.path().join("demo-sin-cifrar.jsonl");
        exportar(&almacen, &ruta, false, None, &parametros_de_prueba()).expect("exportar");
        let texto = std::fs::read_to_string(&ruta).expect("leer el archivo exportado");

        let mut destino = AlmacenEventosSqlite::en_memoria().expect("almacén destino en memoria");
        let primero = importar_texto(&mut destino, &texto).expect("primera importación");
        let segundo = importar_texto(&mut destino, &texto).expect("segunda importación");

        assert!(primero.nuevos > 0);
        assert_eq!(segundo.nuevos, 0);
        assert_eq!(segundo.existentes, primero.nuevos);
        assert!(segundo.rechazados.is_empty());
    }
}
