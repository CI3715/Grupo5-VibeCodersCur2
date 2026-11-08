# ADR 0002: Base de datos del servidor (Postgres gestionado en Neon)

- **Estado:** aceptada
- **Fecha:** 2026-11-07

## Contexto

Hasta la Entrega 4, `servidor/` solo exponía `/ping` y no tenía persistencia propia: todos los datos del usuario (cuentas, movimientos, tasas) viven exclusivamente en el SQLite local de la app, por diseño (RNF de privacidad: nada financiero sale del dispositivo). La Entrega 5 agrega autenticación — registro, inicio de sesión y perfil — y eso sí necesita un almacén centralizado y compartido entre dispositivos: la cuenta de un usuario tiene que existir independientemente de en qué máquina abra la app.

El dominio ya define el contrato (`RepositorioUsuarios` en `servidor/src/aplicacion/puertos.rs`): buscar por id, por nombre de usuario, por correo, y guardar. La capa de aplicación no conoce el motor de base de datos; esta ADR solo decide qué hay detrás de ese puerto.

## Decisión

Postgres como motor, gestionado en **Neon** para producción, con una instancia local idéntica (mismo motor) para desarrollo vía `docker-compose.yml`.

- **Por qué Postgres y no SQLite para el servidor:** el servidor es un proceso compartido entre todos los usuarios y dispositivos (a diferencia del SQLite embebido de la app, que es de un solo dispositivo). Postgres soporta escrituras concurrentes reales sin el cuello de botella de un solo archivo con locks, y las restricciones `UNIQUE` (nombre de usuario, correo en minúsculas) las aplica el propio motor de forma atómica, evitando condiciones de carrera entre registros simultáneos que un chequeo manual en la aplicación no podría garantizar.
- **Por qué Neon y no una instancia de Postgres administrada a mano:** Neon ofrece Postgres estándar (sin extensiones propietarias que nos aten a él) con un plan gratuito suficiente para el proyecto, provisión inmediata por URL de conexión (una sola variable de entorno, `DATABASE_URL`), y branching de bases de datos — útil para probar migraciones sin tocar producción. Al ser Postgres de verdad, el `docker-compose.yml` local y Neon en producción corren exactamente el mismo motor: nada que solo funcione en uno de los dos.
- **Acceso con `sqlx`:** consultas verificadas en tiempo de ejecución (`sqlx::query`/`query_as`, no las macros `query!`/`query_as!`), a propósito — las macros necesitan una base de datos real disponible en el momento de compilar (o un caché `.sqlx` generado contra una), y eso vuelve `cargo build`/`cargo check` dependientes de tener Postgres levantado incluso para quien solo está tocando el dominio o el cliente. Con `sqlx::query`/`query_as` el workspace compila siempre; el costo es que un error de tipos en una consulta se descubre en tiempo de ejecución (cubierto con las pruebas de integración de este módulo), no en compilación.

## Alternativas consideradas

1. **SQLite también para el servidor** (reusar `crates/infraestructura`): descartada — un solo archivo SQLite no da concurrencia real entre procesos/instancias del servidor, y mezclaría en el mismo crate las dependencias de cliente (nada de red) con las del servidor (Postgres, sqlx), rompiendo la fitness function de la Guía 2.5 que exige que `dominio`/`aplicacion` del lado app nunca vean `reqwest`/`tauri`/`rusqlite` cruzados entre capas.
2. **Supabase u otro Postgres gestionado con extras (auth, storage, realtime):** descartada — ya construimos nuestra propia autenticación (Argon2 + JWT) según el contrato de esta entrega; pagar la complejidad de una plataforma completa por solo el motor de base de datos no se justifica.
3. **Macros `sqlx::query!`/`query_as!` con caché offline (`cargo sqlx prepare`):** descartada por ahora — da verificación en tiempo de compilación, pero exige mantener el caché `.sqlx` sincronizado con cada cambio de esquema y commitearlo; con un solo repositorio (`usuarios`) el beneficio no compensa esa fricción. Se puede reconsiderar si el servidor gana más tablas.

## Consecuencias

- `servidor/` gana una capa `infraestructura` propia (módulo, no crate aparte del workspace) con `RepositorioUsuariosPostgres`, paralela a `dominio`/`aplicacion`/`routes`.
- `DATABASE_URL` se vuelve una variable de entorno obligatoria para correr el servidor con persistencia real; sin ella, solo los tests con los fakes de `aplicacion::fakes` siguen funcionando (no dependen de Postgres).
- Las pruebas de integración de `RepositorioUsuariosPostgres` necesitan Postgres corriendo (local vía Docker, o apuntando a una rama de Neon) y no corren en el `cargo test --workspace` por defecto de quien no tiene la base levantada; se documentan en el README cómo activarlas.
- `usuarios` es la única tabla del servidor (INV-16): nada de cuentas, saldos, movimientos ni tasas — eso sigue siendo exclusivamente local en el SQLite de la app.
