# Manual de desarrollador — Cuentas Claras

Este manual es para quien va a cambiar el código: cómo levantar todo en local, dónde va cada cosa, cómo probar y cómo publicar una versión. Para instalar la app como usuario está el [manual de instalación](manual-instalacion.md), y para usarla, el [manual de usuario](manual-usuario.md).

## 1. Qué hay en el repositorio

| Carpeta | Qué es |
|---|---|
| `crates/dominio` | Reglas del negocio: montos, monedas, tasas, cuentas, movimientos, ajustes, categorías y presupuestos. Sin base de datos, red ni interfaz. |
| `crates/aplicacion` | Casos de uso y **puertos** (traits) con sus *fakes* en memoria. Depende solo de `dominio`. |
| `crates/infraestructura` | Adaptadores: SQLite (`rusqlite`), transporte por Git (`git2`) y por carpeta, reloj e ids. |
| `crates/division`, `cifrado`, `sugerencia` | Funciones puras compartidas. `division` lo usan la app y el servidor. |
| `cliente/src-tauri` | La app de escritorio: comandos Tauri, adaptadores de red y de secretos, sincronización y la raíz de composición (`composicion.rs`). |
| `cliente/src` | La interfaz en Next.js (export estático): pantallas en `app/`, componentes y servicios que llaman `invoke()`. |
| `servidor` | API social en Axum con Postgres: usuarios, amistades, grupos y gastos de grupo. Contrato en `servidor/openapi.yaml`. |
| `docs/adr` | Decisiones de arquitectura. Léelas antes de cambiar algo grande; la 0009 explica las capas. |
| `docs/c4` | Diagramas C4 y de secuencia. |

Todo es un solo workspace de Cargo (`Cargo.toml` de la raíz), así que `cargo test --workspace` prueba los crates, la app y el servidor juntos.

## 2. Requisitos

- **Rust** 1.90 o más nuevo (el CI usa 1.99.0). Con `rustup`: `rustup component add rustfmt clippy`.
- **Node.js 22** y npm.
- **Dependencias de Tauri 2:**
  - Windows: WebView2 (viene con Windows 10 y 11) y las herramientas de compilación de C++ de Visual Studio.
  - Linux (Debian/Ubuntu):
    ```bash
    sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file \
      libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev patchelf \
      libsecret-1-dev libdbus-1-dev
    ```
- **Docker**, solo si vas a levantar el servidor o a correr sus pruebas de Postgres.

## 3. Levantar la app

```bash
cd cliente
npm ci
npm run tauri dev
```

La primera compilación tarda varios minutos. La app guarda su SQLite en el directorio de datos de Tauri (`app_data_dir`).

### A qué servidor se conecta

| Cómo | Para qué |
|---|---|
| `SERVER_URL` al ejecutar | Gana siempre. Ej.: `SERVER_URL=http://127.0.0.1:8000 npm run tauri dev` |
| `CUENTAS_CLARAS_SERVIDOR` al compilar | La URL que queda dentro del instalador. `release.yml` la toma de la variable del repositorio. |
| Sin ninguna | `http://localhost:8000` en debug; `https://cuentas-claras-servidor-qv0n.onrender.com` en release. |

La lógica está en `cliente/src-tauri/src/servidor_url.rs`. El tiempo límite es de 70 s porque Render tarda en despertar.

### Dos instancias en la misma máquina

Para probar la sincronización del libro entre dispositivos:

```bash
CUENTAS_CLARAS_DATOS=/tmp/cc-1 CUENTAS_CLARAS_DISPOSITIVO=laptop npm run tauri dev
CUENTAS_CLARAS_DATOS=/tmp/cc-2 CUENTAS_CLARAS_DISPOSITIVO=escritorio npm run tauri dev
```

Más detalle en el README y en `docs/guia-sincronizar-libro.md`.

## 4. Levantar el servidor

```bash
cd servidor
docker compose up -d                 # Postgres 16 en localhost:5432
cp .env.example .env                 # DATABASE_URL, JWT_SECRETO, JWT_VIGENCIA_MINUTOS, PORT
cargo run
curl http://localhost:8000/ping
```

Las migraciones corren solas al arrancar. El despliegue en Render y Neon está en `docs/despliegue-servidor.md`.

## 5. Probar

| Qué | Comando |
|---|---|
| Todas las pruebas de Rust | `cargo test --workspace` |
| Incluir las pruebas de Postgres del servidor | levantar `docker compose` y exportar `DATABASE_URL` antes; sin ella se saltan |
| Formato | `cargo fmt --all --check` |
| Clippy | `cargo clippy --workspace --all-targets -- -D warnings` |
| Lint del cliente | `cd cliente && npm run lint` |
| Tipos y build del cliente | `cd cliente && npm run build` |
| Banco de 50.000 movimientos (lento, a mano) | `cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000_movimientos_informes_anuales_entrega_10` |

El CI (`.github/workflows/ci.yml`) corre todo lo anterior menos el banco en cada pull request, y `main` no acepta un merge con el CI en rojo.

### Pruebas de aptitud

Son pruebas del diseño, no del comportamiento. Si una falla, el cambio rompió una regla de arquitectura:

- `crates/aplicacion/tests/frontera_dependencias.rs`: `dominio` y `aplicacion` no pueden alcanzar `rusqlite`, `tauri`, `reqwest`, `git2`, `keyring` ni los otros adaptadores.
- `inv03_aritmetica_decimal_exacta`, `rnf08_sin_coma_flotante` y la lint `float_arithmetic = "deny"`: nada de coma flotante con dinero.
- `inv16_nada_del_libro_viaja_al_servidor`: la app no le manda al servidor cuentas, movimientos, saldos ni tasas.
- `rnf02_nada_sale_del_dispositivo`: el crate `sugerencia` no usa red ni procesos.

## 6. Cómo agregar una funcionalidad

El camino de siempre, de adentro hacia afuera:

1. **Dominio** (`crates/dominio`): el tipo o la regla, con sus pruebas. Si es dinero, `rust_decimal` y nunca `f64`.
2. **Caso de uso** (`crates/aplicacion/src/casos_uso`): recibe los puertos que necesita y se prueba con los *fakes* de `aplicacion/src/fakes`. Si necesita algo de afuera nuevo, se declara un puerto en `aplicacion/src/puertos`.
3. **Adaptador** (`crates/infraestructura` o `cliente/src-tauri/src/adaptadores`), si hay un puerto nuevo, y se conecta en `composicion.rs`.
4. **Comando Tauri** (`cliente/src-tauri/src/commands`): fino. Toma los parámetros, llama al caso de uso y devuelve un DTO con los montos como texto. Los errores salen como `{ campo, mensaje }`. Se registra en `lib.rs`.
5. **Servicio TypeScript** (`cliente/src/services`): los tipos del DTO y la función con `invoke()`.
6. **Pantalla** (`cliente/src/app`): usa `<MenuNavegacion />`, muestra los montos con `formatearMonto` y se tiene que ver bien a 360 px.

La interfaz no calcula: ni saldos, ni conversiones, ni divisiones, ni avisos. Si una pantalla necesita un resultado antes de guardar, se agrega un comando `previsualizar_*` que use el mismo código del caso de uso sin guardar (ver `previsualizar_movimiento`).

Un evento nuevo del libro también va en `DatosEvento` (`aplicacion/src/puertos/almacen_eventos.rs`) y en `docs/formato-exportacion.md`. Los eventos no se editan ni se borran: una corrección es otro evento (ADR 0011).

## 7. Datos de demostración

```bash
cargo run --example generar_demo -p cliente_cuentas_claras
```

Escribe `demo-entrega-10/libro-demo.jsonl` y `libro-demo.cifrado` (frase: `demo-cuentas-claras-entrega-10`): 14 meses en VES, USD, USDT y EUR, con un mes sin tasa EUR→VES a propósito. Se importa desde la pantalla *Importar una copia*.

## 8. Publicar una versión

1. Subir la versión en los tres archivos: `cliente/package.json`, `cliente/src-tauri/tauri.conf.json` y `[package]` de `cliente/src-tauri/Cargo.toml`. Comprobar con `node scripts/verificar-version-release.mjs`.
2. Si cambiaron dependencias, regenerar los avisos: `node scripts/generar-third-party-notices.mjs` (el CI de licencias falla si quedan desactualizados).
3. Merge a `main` con el CI en verde.
4. Crear y subir la etiqueta con el mismo número:
   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```
5. `release.yml` compila el `.msi`, el `.deb` y el `.apk` desde ese commit, los firma, genera `SHA256SUMS.txt` y publica el Release con `LICENSE` y `THIRD-PARTY-NOTICES`.

La pantalla *Acerca de* enlaza a `releases/tag/v<versión>`, así que la etiqueta y la versión de los archivos tienen que coincidir.

## 9. Reglas del repositorio

- Todo cambio entra por pull request a `main`, con el CI en verde.
- Una decisión que no sea obvia lleva un ADR en `docs/adr` (contexto, decisión, alternativas y consecuencias). Un ADR no se reescribe: si la decisión cambia, se escribe otro que lo reemplaza.
- Una deuda que se acepta a propósito va en `docs/deuda-tecnica.md` con sus cinco datos.
- Licencia MIT (ADR 0006). Una dependencia nueva tiene que tener una licencia de la lista del ADR; el CI de licencias lo revisa.
