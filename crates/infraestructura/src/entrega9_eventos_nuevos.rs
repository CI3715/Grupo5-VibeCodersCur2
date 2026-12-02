//! Pruebas de la Entrega 9 para los eventos nuevos de categorías y
//! presupuestos (renombrar/archivar/eliminar categoría, definir/quitar
//! presupuesto).
//!
//! Estos tipos todavía no existen en el dominio: `CategoriaRenombrada`,
//! `CategoriaArchivada`, `CategoriaEliminada`, `PresupuestoDefinido` y
//! `PresupuestoQuitado` se construyen aquí a mano, como JSON genérico,
//! siguiendo el contrato de campos acordado — Daniela es quien los define
//! como tipos de Rust.
//!
//! Por eso estas pruebas corren solo contra [`AlmacenEventosSqlite`], al
//! nivel crudo de [`EventoAlmacenado`], y NO contra el contrato genérico
//! `AlmacenEventos` (memoria vs. SQLite) de `contratos_almacen.rs`:
//! `DatosEvento` es un enum cerrado sin variante para estos tipos, y el
//! almacén en memoria solo sabe guardar `EventoLibro`/`DatosEvento`. Si
//! hiciera falta probarlos también en memoria, habría que agregarle a
//! `DatosEvento` una variante genérica (algo como
//! `Desconocido { tipo: String, datos: serde_json::Value }`) — eso se
//! propone y se espera confirmación antes de tocar `aplicacion`/`dominio`,
//! no se hace acá.
//!
//! Ninguna prueba de este archivo abre una conexión de red: todo corre
//! contra SQLite en memoria o un archivo temporal, y el cifrado/descifrado
//! es una función pura en el mismo proceso.

use cifrado::{ParametrosKdf, cifrar, descifrar};
use serde_json::{Value, json};

use crate::sqlite_eventos::{AlmacenEventosSqlite, EventoAlmacenado};

// ----------------------------------------------------------------------
// Helpers para construir eventos a mano y para el formato de exportación
// (JSON Lines, docs/formato-exportacion.md).
// ----------------------------------------------------------------------

fn evento(
    id: &str,
    tipo: &str,
    registrado_en: &str,
    dispositivo: &str,
    datos: Value,
) -> EventoAlmacenado {
    let cuenta_id = datos
        .get("cuenta_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let origen_id = datos
        .get("origen_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    EventoAlmacenado {
        id: id.to_string(),
        tipo: tipo.to_string(),
        registrado_en: registrado_en.to_string(),
        dispositivo: dispositivo.to_string(),
        datos: serde_json::to_string(&datos).expect("json! siempre serializa"),
        cuenta_id,
        origen_id,
    }
}

fn categoria_renombrada(
    id: &str,
    categoria_id: &str,
    nombre: &str,
    cuando: &str,
) -> EventoAlmacenado {
    evento(
        id,
        "CategoriaRenombrada",
        cuando,
        "dispositivo-1",
        json!({ "categoria_id": categoria_id, "nombre": nombre }),
    )
}

fn categoria_archivada(id: &str, categoria_id: &str, cuando: &str) -> EventoAlmacenado {
    evento(
        id,
        "CategoriaArchivada",
        cuando,
        "dispositivo-1",
        json!({ "categoria_id": categoria_id }),
    )
}

fn categoria_eliminada(
    id: &str,
    categoria_id: &str,
    cuando: &str,
    dispositivo: &str,
) -> EventoAlmacenado {
    evento(
        id,
        "CategoriaEliminada",
        cuando,
        dispositivo,
        json!({ "categoria_id": categoria_id }),
    )
}

fn presupuesto_definido(
    id: &str,
    categoria_id: &str,
    limite: &str,
    cuando: &str,
) -> EventoAlmacenado {
    evento(
        id,
        "PresupuestoDefinido",
        cuando,
        "dispositivo-1",
        json!({
            "categoria_id": categoria_id,
            "limite": limite,
            "moneda": "USD",
            "umbral": "0.8",
            "desde_mes": "2026-11",
        }),
    )
}

fn presupuesto_quitado(id: &str, categoria_id: &str, cuando: &str) -> EventoAlmacenado {
    evento(
        id,
        "PresupuestoQuitado",
        cuando,
        "dispositivo-1",
        json!({ "categoria_id": categoria_id }),
    )
}

fn movimiento_gasto(
    id: &str,
    cuenta_id: &str,
    categoria_id: &str,
    fecha: &str,
    cuando: &str,
    dispositivo: &str,
) -> EventoAlmacenado {
    evento(
        id,
        "MovimientoRegistrado",
        cuando,
        dispositivo,
        json!({
            "movimiento_id": id,
            "cuenta_id": cuenta_id,
            "tipo": "gasto",
            "monto": "10.00",
            "fecha": fecha,
            "categoria_id": categoria_id,
        }),
    )
}

/// Serializa eventos siguiendo exactamente el formato JSON Lines de
/// `docs/formato-exportacion.md` (encabezado + un evento por línea).
fn eventos_a_jsonl(eventos: &[EventoAlmacenado], exportado_en: &str) -> Vec<u8> {
    let mut salida = serde_json::to_string(&json!({
        "formato": "cuentas-claras-libro",
        "version": 1,
        "exportado_en": exportado_en,
        "eventos": eventos.len(),
    }))
    .expect("el encabezado siempre serializa");
    salida.push('\n');

    for evento in eventos {
        let datos: Value =
            serde_json::from_str(&evento.datos).expect("datos ya es JSON válido al guardarse");
        let linea = json!({
            "id": evento.id,
            "tipo": evento.tipo,
            "registrado_en": evento.registrado_en,
            "dispositivo": evento.dispositivo,
            "datos": datos,
        });
        salida.push_str(&serde_json::to_string(&linea).expect("la línea siempre serializa"));
        salida.push('\n');
    }

    salida.into_bytes()
}

/// Lee el formato JSON Lines y devuelve los eventos, sin validar el
/// encabezado a fondo (eso es de quien implemente `FormatoLibro`): esto
/// solo prueba que el contenido sobrevive un viaje de ida y vuelta.
fn jsonl_a_eventos(contenido: &[u8]) -> Vec<EventoAlmacenado> {
    let texto = std::str::from_utf8(contenido).expect("el contenido es UTF-8");
    let mut lineas = texto.lines();
    lineas.next().expect("falta la línea de encabezado");

    lineas
        .filter(|linea| !linea.is_empty())
        .map(|linea| {
            let valor: Value = serde_json::from_str(linea).expect("línea JSON válida");
            evento(
                valor["id"].as_str().expect("id"),
                valor["tipo"].as_str().expect("tipo"),
                valor["registrado_en"].as_str().expect("registrado_en"),
                valor["dispositivo"].as_str().expect("dispositivo"),
                valor["datos"].clone(),
            )
        })
        .collect()
}

fn ordenar_por_id(eventos: &mut [EventoAlmacenado]) {
    eventos.sort_by(|a, b| a.id.cmp(&b.id));
}

// ----------------------------------------------------------------------
// 1. Inserción, lectura y orden determinista de los tipos nuevos.
// ----------------------------------------------------------------------

#[test]
fn inserta_y_lee_cada_tipo_de_evento_nuevo_sin_perder_datos() {
    let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

    let originales = vec![
        categoria_renombrada(
            "ev-1",
            "cat-comida",
            "Comida y bebida",
            "2026-11-01T08:00:00Z",
        ),
        categoria_archivada("ev-2", "cat-ocio", "2026-11-02T08:00:00Z"),
        categoria_eliminada("ev-3", "cat-viejo", "2026-11-03T08:00:00Z", "dispositivo-1"),
        presupuesto_definido("ev-4", "cat-comida", "500.00", "2026-11-04T08:00:00Z"),
        presupuesto_quitado("ev-5", "cat-ocio", "2026-11-05T08:00:00Z"),
    ];

    for original in &originales {
        assert!(
            almacen.insertar(original).expect("no se pudo insertar"),
            "se esperaba que {} fuera nuevo",
            original.id
        );
    }

    let mut leidos = almacen.listar().expect("no se pudo listar");
    ordenar_por_id(&mut leidos);
    let mut esperados = originales;
    ordenar_por_id(&mut esperados);
    assert_eq!(leidos, esperados);
}

#[test]
fn orden_determinista_se_mantiene_con_eventos_nuevos_y_viejos_mezclados() {
    let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

    // Se insertan fuera de orden a propósito.
    almacen
        .insertar(&presupuesto_definido(
            "p-1",
            "cat-comida",
            "500.00",
            "2026-11-20T10:00:00Z",
        ))
        .unwrap();
    almacen
        .insertar(&movimiento_gasto(
            "m-1",
            "c-1",
            "cat-comida",
            "2026-11-10",
            "2026-11-10T09:00:00Z",
            "dispositivo-1",
        ))
        .unwrap();
    almacen
        .insertar(&categoria_renombrada(
            "r-1",
            "cat-comida",
            "Comida",
            "2026-11-15T09:30:00Z",
        ))
        .unwrap();

    let ids: Vec<String> = almacen
        .listar()
        .expect("no se pudo listar")
        .into_iter()
        .map(|e| e.id)
        .collect();

    assert_eq!(ids, vec!["m-1", "r-1", "p-1"]);
}

/// Un tipo de evento que todavía no conoce nadie (ni siquiera uno de los 5
/// nuevos de esta entrega) se guarda y se lee tal cual: el almacén guarda
/// eventos genéricos, la interpretación es de la proyección.
#[test]
fn un_tipo_de_evento_totalmente_desconocido_se_guarda_y_se_lee_sin_fallar() {
    let almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

    let futuro = evento(
        "ev-futuro",
        "TipoQueTodaviaNoExiste",
        "2026-11-20T10:00:00Z",
        "dispositivo-1",
        json!({ "algo": "que no conocemos todavía" }),
    );

    assert!(almacen.insertar(&futuro).expect("no se pudo insertar"));

    let leidos = almacen.listar().expect("no se pudo listar");
    assert_eq!(leidos, vec![futuro]);
}

// ----------------------------------------------------------------------
// 2. `importar`: nuevo / existente / rechazado, con los tipos nuevos.
// ----------------------------------------------------------------------

#[test]
fn importar_reconoce_existentes_y_rechaza_conflictos_entre_eventos_nuevos() {
    let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

    let original = presupuesto_definido("p-1", "cat-comida", "500.00", "2026-11-04T08:00:00Z");
    almacen
        .insertar(&original)
        .expect("no se pudo insertar el original");

    let nuevo = categoria_archivada("c-1", "cat-ocio", "2026-11-05T08:00:00Z");
    let informe = almacen
        .importar(&[original.clone(), nuevo.clone()])
        .expect("importar debe funcionar");

    assert_eq!(informe.nuevos, 1);
    assert_eq!(informe.existentes, 1);
    assert!(informe.rechazados.is_empty());

    // Mismo id "p-1", otro límite: se rechaza, el original no cambia.
    let en_conflicto = presupuesto_definido("p-1", "cat-comida", "999.99", "2026-11-04T08:00:00Z");
    let informe = almacen
        .importar(&[en_conflicto])
        .expect("importar debe funcionar aunque rechace algo");

    assert_eq!(informe.nuevos, 0);
    assert_eq!(informe.existentes, 0);
    assert_eq!(informe.rechazados.len(), 1);
    assert_eq!(informe.rechazados[0].id, "p-1");

    let eventos = almacen.listar().expect("no se pudo listar");
    assert_eq!(eventos.len(), 2, "no se duplicó ni se perdió nada");
    assert!(eventos.contains(&original), "el original no debe cambiar");
}

// ----------------------------------------------------------------------
// 3. Exportar / importar (con y sin cifrar) preserva los eventos nuevos.
// ----------------------------------------------------------------------

const PARAMETROS_KDF_DE_PRUEBA: (u32, u32, u32) = (8, 1, 1); // baratos: solo para que la prueba sea rápida.
const FRASE_DE_PRUEBA: &str = "una frase de prueba bien larga";

fn eventos_de_ejemplo() -> Vec<EventoAlmacenado> {
    vec![
        categoria_renombrada(
            "ev-1",
            "cat-comida",
            "Comida y bebida",
            "2026-11-01T08:00:00Z",
        ),
        categoria_archivada("ev-2", "cat-ocio", "2026-11-02T08:00:00Z"),
        presupuesto_definido("ev-3", "cat-comida", "500.00", "2026-11-03T08:00:00Z"),
        movimiento_gasto(
            "ev-4",
            "c-1",
            "cat-comida",
            "2026-11-04",
            "2026-11-04T08:00:00Z",
            "dispositivo-1",
        ),
    ]
}

#[test]
fn exportar_e_importar_sin_cifrar_preserva_los_eventos_nuevos() {
    let originales = eventos_de_ejemplo();
    let archivo = eventos_a_jsonl(&originales, "2026-11-20T12:00:00Z");

    let recuperados = jsonl_a_eventos(&archivo);
    let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
    let informe = almacen.importar(&recuperados).expect("no se pudo importar");

    assert_eq!(informe.nuevos, originales.len() as u32);
    assert!(informe.rechazados.is_empty());

    let mut leidos = almacen.listar().expect("no se pudo listar");
    ordenar_por_id(&mut leidos);
    let mut esperados = originales;
    ordenar_por_id(&mut esperados);
    assert_eq!(leidos, esperados);
}

#[test]
fn exportar_e_importar_cifrado_preserva_los_eventos_nuevos() {
    let originales = eventos_de_ejemplo();
    let archivo_en_claro = eventos_a_jsonl(&originales, "2026-11-20T12:00:00Z");

    let (memoria_kib, iteraciones, paralelismo) = PARAMETROS_KDF_DE_PRUEBA;
    let params = ParametrosKdf::nuevos(memoria_kib, iteraciones, paralelismo)
        .expect("parámetros de prueba válidos");
    let archivo_cifrado =
        cifrar(&archivo_en_claro, FRASE_DE_PRUEBA, &params).expect("no se pudo cifrar");

    // El contenido cifrado no debe dejar ver ningún campo en claro.
    assert!(!String::from_utf8_lossy(&archivo_cifrado).contains("cat-comida"));

    let descifrado = descifrar(&archivo_cifrado, FRASE_DE_PRUEBA).expect("no se pudo descifrar");
    assert_eq!(descifrado, archivo_en_claro);

    let recuperados = jsonl_a_eventos(&descifrado);
    let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
    let informe = almacen.importar(&recuperados).expect("no se pudo importar");

    assert_eq!(informe.nuevos, originales.len() as u32);

    let mut leidos = almacen.listar().expect("no se pudo listar");
    ordenar_por_id(&mut leidos);
    let mut esperados = originales;
    ordenar_por_id(&mut esperados);
    assert_eq!(leidos, esperados);

    // La frase incorrecta no descifra nada.
    assert!(descifrar(&archivo_cifrado, "otra frase bien larga tambien").is_err());
}

#[test]
fn importar_el_mismo_archivo_dos_veces_es_idempotente() {
    let originales = eventos_de_ejemplo();
    let archivo = eventos_a_jsonl(&originales, "2026-11-20T12:00:00Z");
    let recuperados = jsonl_a_eventos(&archivo);

    let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");

    let primera = almacen.importar(&recuperados).expect("primera importación");
    assert_eq!(primera.nuevos, originales.len() as u32);
    assert_eq!(primera.existentes, 0);

    let segunda = almacen.importar(&recuperados).expect("segunda importación");
    assert_eq!(segunda.nuevos, 0);
    assert_eq!(segunda.existentes, originales.len() as u32);
    assert!(segunda.rechazados.is_empty());

    assert_eq!(
        almacen.listar().expect("no se pudo listar").len(),
        originales.len()
    );
}

/// Una copia exportada antes de esta entrega (sin ningún evento de
/// categoría/presupuesto nuevo) debe seguir importándose sin problema: el
/// almacén nunca exigió conocer estos tipos para aceptar un archivo.
#[test]
fn importa_una_copia_vieja_de_la_entrega_8_sin_los_eventos_nuevos() {
    let copia_vieja = vec![
        evento(
            "ev-cuenta",
            "CuentaCreada",
            "2026-10-01T08:00:00Z",
            "dispositivo-viejo",
            json!({
                "cuenta_id": "c-1",
                "nombre": "Efectivo",
                "tipo": "efectivo",
                "moneda": "USD",
                "saldo_inicial": "100.00",
            }),
        ),
        // CategoriaCreada "de antes" de que existiera padre_id: sin esa
        // clave. El almacén no la necesita para guardar/leer el evento.
        evento(
            "ev-categoria",
            "CategoriaCreada",
            "2026-10-01T08:01:00Z",
            "dispositivo-viejo",
            json!({ "categoria_id": "cat-comida", "nombre": "Comida", "tipo": "gasto" }),
        ),
        movimiento_gasto(
            "ev-mov",
            "c-1",
            "cat-comida",
            "2026-10-05",
            "2026-10-05T08:00:00Z",
            "dispositivo-viejo",
        ),
    ];
    let archivo = eventos_a_jsonl(&copia_vieja, "2026-10-10T08:00:00Z");
    let recuperados = jsonl_a_eventos(&archivo);

    let mut almacen = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir en memoria");
    let informe = almacen
        .importar(&recuperados)
        .expect("una copia vieja debe importarse igual");

    assert_eq!(informe.nuevos, 3);
    assert!(informe.rechazados.is_empty());
    assert_eq!(almacen.listar().expect("no se pudo listar").len(), 3);
}

// ----------------------------------------------------------------------
// 4. Dos dispositivos offline, cada uno crea categorías/presupuestos: la
// sincronización converge sin importar el orden.
//
// Nota: esto prueba la convergencia directamente sobre
// `listar`/`importar` (lo que exporta/importa cada dispositivo), no a
// través de `SincronizarLibro`/`TransporteCarpeta`: esos operan sobre
// `EventoLibro`/`DatosEvento`, que todavía no conocen estos eventos. No
// hay ninguna conexión de red en esta simulación: cada "dispositivo" es
// un `AlmacenEventosSqlite` en memoria, y "sincronizar" es listar() de
// uno e importar() en el otro, en el mismo proceso.
// ----------------------------------------------------------------------

fn fusionar(receptor: &mut AlmacenEventosSqlite, emisor: &AlmacenEventosSqlite) {
    let eventos_del_emisor = emisor.listar().expect("no se pudo listar el emisor");
    receptor
        .importar(&eventos_del_emisor)
        .expect("no se pudo importar en el receptor");
}

fn preparar_dos_dispositivos() -> (AlmacenEventosSqlite, AlmacenEventosSqlite) {
    let dispositivo_a = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir A");
    let dispositivo_b = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir B");

    dispositivo_a
        .insertar(&presupuesto_definido(
            "p-a",
            "cat-comida",
            "500.00",
            "2026-11-10T08:00:00Z",
        ))
        .unwrap();
    dispositivo_a
        .insertar(&categoria_renombrada(
            "r-a",
            "cat-ocio",
            "Ocio y entretenimiento",
            "2026-11-11T08:00:00Z",
        ))
        .unwrap();

    dispositivo_b
        .insertar(&presupuesto_quitado(
            "q-b",
            "cat-viejo",
            "2026-11-12T08:00:00Z",
        ))
        .unwrap();
    dispositivo_b
        .insertar(&categoria_archivada(
            "a-b",
            "cat-viejo",
            "2026-11-13T08:00:00Z",
        ))
        .unwrap();

    (dispositivo_a, dispositivo_b)
}

#[test]
fn dos_dispositivos_convergen_sin_importar_el_orden_de_sincronizacion() {
    // Orden 1: A -> B, luego B -> A.
    let (mut a1, mut b1) = preparar_dos_dispositivos();
    fusionar(&mut b1, &a1);
    fusionar(&mut a1, &b1);

    // Orden 2 (el mismo punto de partida, pero al revés): B -> A, luego A -> B.
    let (mut a2, mut b2) = preparar_dos_dispositivos();
    fusionar(&mut a2, &b2);
    fusionar(&mut b2, &a2);

    let mut final_1a = a1.listar().expect("no se pudo listar");
    let mut final_1b = b1.listar().expect("no se pudo listar");
    let mut final_2a = a2.listar().expect("no se pudo listar");
    let mut final_2b = b2.listar().expect("no se pudo listar");
    for lista in [&mut final_1a, &mut final_1b, &mut final_2a, &mut final_2b] {
        ordenar_por_id(lista);
    }

    assert_eq!(
        final_1a.len(),
        4,
        "debe quedar la unión de los dos dispositivos"
    );
    assert_eq!(final_1a, final_1b, "A y B deben converger al mismo estado");
    assert_eq!(
        final_1a, final_2a,
        "el resultado no debe depender del orden"
    );
    assert_eq!(final_2a, final_2b);
}

/// Dos dispositivos offline crean categorías distintas con el mismo
/// nombre: al sincronizar, las dos quedan (no hay fusión "inteligente"
/// por nombre, cada evento es inmutable y se identifica por su id).
#[test]
fn categorias_con_el_mismo_nombre_en_dispositivos_distintos_se_mantienen_las_dos() {
    let dispositivo_a = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir A");
    let dispositivo_b = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir B");

    dispositivo_a
        .insertar(&categoria_renombrada(
            "cat-a",
            "cat-a",
            "Mascotas",
            "2026-11-10T08:00:00Z",
        ))
        .unwrap();
    dispositivo_b
        .insertar(&categoria_renombrada(
            "cat-b",
            "cat-b",
            "Mascotas",
            "2026-11-10T09:00:00Z",
        ))
        .unwrap();

    let mut dispositivo_a = dispositivo_a;
    let mut dispositivo_b = dispositivo_b;
    fusionar(&mut dispositivo_a, &dispositivo_b);
    fusionar(&mut dispositivo_b, &dispositivo_a);

    let eventos = dispositivo_a.listar().expect("no se pudo listar");
    assert_eq!(
        eventos.len(),
        2,
        "las dos categorías 'Mascotas' deben quedar"
    );
}

/// Un dispositivo elimina una categoría sin haber visto todavía el gasto
/// que otro dispositivo (también offline) registró en esa misma
/// categoría: al sincronizar, se guardan los dos eventos; decidir qué
/// significa "un gasto en una categoría eliminada" es de la proyección,
/// no de este almacén.
#[test]
fn eliminar_una_categoria_no_borra_el_gasto_que_otro_dispositivo_le_registro_sin_sincronizar() {
    let dispositivo_a = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir A");
    let dispositivo_b = AlmacenEventosSqlite::en_memoria().expect("no se pudo abrir B");

    dispositivo_a
        .insertar(&categoria_eliminada(
            "elim-1",
            "cat-comida",
            "2026-11-10T08:00:00Z",
            "dispositivo-a",
        ))
        .unwrap();
    dispositivo_b
        .insertar(&movimiento_gasto(
            "mov-1",
            "c-1",
            "cat-comida",
            "2026-11-10",
            "2026-11-10T09:00:00Z",
            "dispositivo-b",
        ))
        .unwrap();

    let mut dispositivo_a = dispositivo_a;
    let mut dispositivo_b = dispositivo_b;
    fusionar(&mut dispositivo_a, &dispositivo_b);
    fusionar(&mut dispositivo_b, &dispositivo_a);

    for almacen in [&dispositivo_a, &dispositivo_b] {
        let ids: Vec<String> = almacen
            .listar()
            .expect("no se pudo listar")
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert!(ids.contains(&"elim-1".to_string()));
        assert!(ids.contains(&"mov-1".to_string()));
    }
}
