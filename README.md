# Grupo5-VibeCodersCur2

## Estructura del repositorio

El código Rust vive en un workspace de Cargo en la raíz ([ADR 0001](docs/adr/0001-organizacion-del-repositorio.md)):

```
crates/dominio/          tipos y reglas del negocio (Moneda, Monto, Cuenta)
crates/aplicacion/       casos de uso y puertos
crates/infraestructura/  implementaciones reales de los puertos (SQLite, reloj, UUID)
cliente/src-tauri/       app de escritorio: comandos Tauri y raíz de composición
cliente/src/             interfaz Next.js
servidor/                servidor Axum
```

Las dependencias apuntan hacia adentro: `app → infraestructura → aplicacion → dominio`. Hay un solo `Cargo.lock` y una sola carpeta `target/`, ambos en la raíz.

## Servidor

Esta sección describe cómo instalar y ejecutar el servidor Rust del proyecto.

### Requisitos

- Git.
- Rust 1.85 o posterior y Cargo.

Verifica que estén disponibles en una terminal:

```bash
git --version
rustc --version
cargo --version
```

Si un comando no se reconoce, instala la herramienta correspondiente desde su página oficial:

- **Git:** descarga el instalador para tu sistema operativo desde [git-scm.com/downloads](https://git-scm.com/downloads) y sigue las instrucciones.
- **Rust y Cargo:** instálalos desde [rustup.rs](https://rustup.rs/). Cargo se instala junto con Rust. La versión de `rustc` debe ser 1.85 o posterior; si es anterior, actualiza Rust con `rustup update`.

Después de instalar, abre una terminal nueva y vuelve a ejecutar los comandos de verificación.

### Descargar el proyecto

Clona el repositorio desde GitHub.

```bash
git clone https://github.com/CI3715/Grupo5-VibeCodersCur2.git
cd Grupo5-VibeCodersCur2/servidor
```

### Ejecutar el servidor

Desde la carpeta `servidor`, ejecuta:

```bash
cargo run
```

La primera ejecución descarga las dependencias declaradas en `Cargo.toml` y compila el servidor. Cuando aparezca el mensaje `Servidor ejecutándose en http://127.0.0.1:8000`, el servidor está listo. Mantén esa terminal abierta.

### Verificación

En un navegador o en otra terminal, visita estas direcciones:

- `http://127.0.0.1:8000/` muestra `API de Cuentas Claras`.
- `http://127.0.0.1:8000/ping` devuelve un JSON indicando que el servidor está activo.

También puedes probarlos desde otra terminal con `curl`:

```bash
curl http://127.0.0.1:8000/
curl http://127.0.0.1:8000/ping
```

## Cliente

El cliente está hecho con Next.js y React. Se puede ejecutar en el navegador durante el desarrollo o, de forma opcional, como aplicación de escritorio mediante Tauri.

### Requisitos para ejecutar el cliente en el navegador

- Node.js 22 LTS (versión 22.13 o posterior). npm se instala junto con Node.js.

Si todavía no tienes Node.js, instálalo antes de continuar:

- **Node.js:** descarga e instala la versión 22 LTS desde [nodejs.org/en/download](https://nodejs.org/en/download). El instalador incluye npm.

Después de la instalación, abre una terminal nueva y verifica que los comandos estén disponibles:

```bash
node --version
npm --version
```

`node --version` debe mostrar `v22` y la versión debe ser 22.13 o posterior.

### Descargar e iniciar el cliente

Desde la raíz del repositorio, entra en la carpeta del cliente:

```bash
cd cliente
```

Instala las dependencias y ejecuta la interfaz:

```bash
npm ci
npm run tauri dev
```

La primera ejecución de `npm ci` descarga las dependencias del proyecto y puede tardar unos minutos. Para verificar una compilación de producción, puedes ejecutar `npm run build`; no es necesario para iniciar el modo de desarrollo.
