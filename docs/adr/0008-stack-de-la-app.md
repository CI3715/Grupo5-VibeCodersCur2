# ADR 0008: Stack de la app (Tauri 2, Next.js en export estático y núcleo en Rust)

- **Estado:** aceptada. Lo que dice de Android lo reemplaza el ADR 0013.
- **Fecha:** 2026-12-06 (documenta una decisión que ya estaba en uso)

## Contexto

La app tiene que funcionar sin conexión, guardar el libro personal solo en el dispositivo (RNF-02, INV-16), hacer aritmética decimal exacta (INV-03) y publicarse como instalador de escritorio (`.msi` en Windows y `.deb` en Linux en la Entrega 10). El servidor ya estaba en Rust con Axum, y la Guía pide que las reglas del negocio vivan en un núcleo verificable, no en la interfaz.

## Decisión

- **Contenedor:** Tauri 2. La ventana usa el WebView del sistema y el proceso nativo es Rust.
- **Interfaz:** Next.js 16 con React 19 y Tailwind 4, compilado con `output: "export"`. Tauri carga los archivos estáticos de `cliente/out/`; no corre ningún servidor de Node.
- **Núcleo:** los crates `dominio` y `aplicacion` en Rust (ver ADR 0001 y ADR 0009). La interfaz solo llama comandos con `invoke()` y muestra lo que recibe.
- **Persistencia local:** SQLite con `rusqlite` (`bundled`, así no depende de una librería del sistema), en el `app_data_dir` de Tauri.
- **Secretos:** `keyring` (Credential Manager en Windows, Secret Service en Linux) para el token de sesión, la frase del libro y las credenciales de Git.
- **Red:** `reqwest` solo en los adaptadores que hablan con el servidor. La URL sale de `servidor_url.rs` (variable de build `CUENTAS_CLARAS_SERVIDOR`).
- **Montos:** `rust_decimal` en todo el núcleo; en la interfaz los montos viajan y se formatean como texto, sin `Number` ni `parseFloat`.

## Alternativas consideradas

1. **Electron:** el mismo modelo de interfaz web, pero cada instalador carga un Chromium y un Node completos (más de 80 MB) y el núcleo tendría que ser JavaScript o un addon nativo. Sin aritmética decimal nativa.
2. **Flutter:** un solo código para escritorio y móvil, pero obliga a Dart en el núcleo o a un puente FFI con Rust.
3. **PWA en el navegador:** sin instalador y sin acceso al almacén de secretos del sistema; el libro quedaría en IndexedDB, que el navegador puede borrar.
4. **Next.js con servidor (rutas de API):** rompería el funcionamiento sin conexión y metería un proceso de Node dentro de la app.

## Consecuencias

- Los instaladores pesan poco (WebView del sistema) y el núcleo es el mismo Rust que se prueba con `cargo test`.
- Next.js en export estático no admite rutas de API, Server Actions ni `next/image` optimizado; todo pasa por comandos de Tauri. Las fuentes son las del sistema porque la app no puede descargar nada al arrancar.
- Hay que compilar en cada sistema: el `.msi` en Windows y el `.deb` en Linux (lo hace `release.yml`).
- Android es posible con Tauri 2, pero quedó fuera de la Entrega 10 por decisión del profesor (ver `docs/deuda-tecnica.md`).
- En Linux, `keyring` necesita un Secret Service en ejecución (gnome-keyring o similar).
