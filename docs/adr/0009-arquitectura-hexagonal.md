# ADR 0009: Arquitectura hexagonal con puertos en `aplicacion`

- **Estado:** aceptada
- **Fecha:** 2026-12-06 (documenta una estructura que ya estaba en uso)

## Contexto

La Guía Técnica (2.1) pide fronteras arquitectónicas visibles y verificables. El ADR 0001 fijó los crates y la dirección de las dependencias; este ADR fija cómo se conectan: qué es un puerto, dónde vive cada adaptador y qué hace la raíz de composición. En una revisión anterior el profesor encontró reglas del negocio repetidas en TypeScript, así que también deja escrito qué le toca a la interfaz.

## Decisión

### Capas

| Capa | Dónde | Qué contiene | De qué depende |
|---|---|---|---|
| Dominio | `crates/dominio` | Montos, monedas, tasas, cuentas, movimientos, ajustes, categorías, presupuestos y sus reglas | `rust_decimal`, `chrono`, `serde`, `thiserror` |
| Aplicación | `crates/aplicacion` | Casos de uso y **puertos** (traits) | solo `dominio` |
| Infraestructura | `crates/infraestructura` | Adaptadores: SQLite, transportes de Git y carpeta, reloj, ids | `aplicacion`, `rusqlite`, `git2` |
| App | `cliente/src-tauri` | Comandos Tauri, adaptadores de red y de secretos, raíz de composición | todo lo anterior |
| Interfaz | `cliente/src` | Pantallas y servicios que llaman `invoke()` | nada del núcleo |

Los crates `division`, `cifrado` y `sugerencia` son funciones puras aparte; `division` lo comparten app y servidor para que la vista previa y el cálculo real nunca difieran.

### Puertos

Los define `aplicacion/src/puertos`: `AlmacenEventos`, `Reloj`, `GeneradorIds`, `IdentificadorDispositivo`, `ClienteSocial`, `AlmacenSesion`, `TransporteSincronizacion`, `AlmacenSincronizacionLibro`, `CifradorLibro` y `FormatoLibro`. Cada uno tiene un adaptador real y un falso en `aplicacion/src/fakes`, que usan las pruebas de los casos de uso.

### Raíz de composición

`cliente/src-tauri/src/composicion.rs` es el único lugar que elige las implementaciones reales y las arma al iniciar. Los comandos Tauri reciben esas piezas ya construidas.

### Qué hace cada lado del `invoke()`

- **Comandos:** finos. Toman parámetros, llaman un caso de uso y pasan el resultado a un DTO con montos como texto. Los errores salen como `{ campo, mensaje }`.
- **Interfaz:** muestra, formatea y valida forma (campo vacío). No calcula saldos, conversiones, divisiones ni avisos. Si una pantalla necesita un resultado antes de guardar, lo pide al núcleo con un comando de vista previa que usa el mismo código que el caso real (`previsualizar_division`, `previsualizar_movimiento`, `previsualizar_correccion`).

El servidor sigue la misma división dentro de su crate (`servidor/src/dominio`, `aplicacion`, `infraestructura`, `routes`).

## Alternativas consideradas

1. **Capas como módulos de un solo crate:** la regla de dependencia quedaría a la disciplina del equipo. Con crates, `dominio` no puede usar SQLite porque no lo declara.
2. **Casos de uso dentro de los comandos Tauri:** menos archivos, pero las reglas quedarían atadas a Tauri y no se podrían probar sin levantar la app.
3. **Lógica en la interfaz con el núcleo solo para guardar:** era lo que pasaba con las ramas `if(!usarTauri())`. Duplicaba reglas en TypeScript, con coma flotante; se quitó en las entregas 9 y 10.

## Consecuencias

- Los casos de uso se prueban en memoria con los falsos, sin SQLite ni red.
- Cambiar SQLite, el transporte o el servidor solo toca un adaptador y la raíz de composición.
- Pruebas de aptitud que ya verifican la frontera: `inv03_aritmetica_decimal_exacta`, `rnf08_sin_coma_flotante` y la lint `float_arithmetic = "deny"` en `dominio`; `inv16_nada_del_libro_viaja_al_servidor` en la app; `rnf02_nada_sale_del_dispositivo` en `sugerencia`.
- Pendiente: una prueba que falle si `dominio` o `aplicacion` declaran `rusqlite`, `tauri` o `reqwest` (`cargo tree` o `cargo-deny`), y un CI que corra todas estas pruebas en cada PR y bloquee la fusión.
