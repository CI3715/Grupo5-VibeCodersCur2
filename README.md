# Grupo5-VibeCodersCur2

## Descripción y Estructura del Repositorio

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

## Requisitos Previos Generales

- Git.
- Rust 1.90 o posterior y Cargo.
- **Node.js**: Versión 22 LTS (22.13 o posterior). Descárgala desde [nodejs.org](https://nodejs.org/en/download) (el instalador incluye `npm`).

Verifica que estén disponibles en una terminal:

```bash
git --version
rustc --version
cargo --version
node --version
npm --version
```

Si un comando no se reconoce, instala la herramienta correspondiente desde su página oficial:

- **Git:** descarga el instalador para tu sistema operativo desde [git-scm.com/downloads](https://git-scm.com/downloads) y sigue las instrucciones.
- **Rust y Cargo:** instálalos desde [rustup.rs](https://rustup.rs/). Cargo se instala junto con Rust. La versión de `rustc` debe ser 1.90 o posterior; si es anterior, actualiza Rust con `rustup update`.

Después de instalar, abre una terminal nueva y vuelve a ejecutar los comandos de verificación.

## Configuración y Ejecución

Clona el repositorio desde GitHub.

```bash
git clone https://github.com/CI3715/Grupo5-VibeCodersCur2.git
cd Grupo5-VibeCodersCur2/servidor
```

## Servidor

Esta sección describe cómo instalar y ejecutar el servidor Rust del proyecto.

Desde la carpeta `servidor`, ejecuta:

```bash
cargo run
```

La primera ejecución descarga las dependencias declaradas en `Cargo.toml` y compila el servidor. Cuando aparezca el mensaje `Servidor ejecutándose en http://127.0.0.1:8000`, el servidor está listo. Mantén esa terminal abierta.

#### Verificación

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

## Base de datos local

La aplicación de escritorio crea el archivo `cuentas-claras.db` en el directorio de datos de la aplicación. Tauri determina ese directorio según el sistema operativo y el identificador `com.vibecoders.cuentasclaras`:

- **Windows:** `%APPDATA%\com.vibecoders.cuentasclaras\cuentas-claras.db` (normalmente dentro de `C:\Users\<usuario>\AppData\Roaming`).
- **Linux:** `$XDG_DATA_HOME/com.vibecoders.cuentasclaras/cuentas-claras.db`; si `XDG_DATA_HOME` no está definido, `~/.local/share/com.vibecoders.cuentasclaras/cuentas-claras.db`.

La carpeta se crea automáticamente al iniciar la aplicación. En desarrollo, la ruta completa también aparece en el log con el prefijo `Base de datos:`.

## Pruebas y validación

Se necesita Rust 1.90 o posterior. Desde la raíz del repositorio —la carpeta que contiene el `Cargo.toml` del workspace— ejecuta:

```bash
cargo test --workspace
```

El comando compila y ejecuta las pruebas de todos los crates miembros del workspace, incluidas las pruebas de documentación. Espera a que Cargo termine y confirma que el resumen final indique que las pruebas pasaron; si alguna falla, Cargo mostrará el crate y la prueba correspondiente.

### Ejecucion del ejemplo contable de la Sección 2.2

```bash
cargo test -p dominio --test ejemplo_contable_1750
```

### Verificacion los contratos de almacenamiento
 ```bash
 cargo test -p infraestructura contratos_almacen
 ```