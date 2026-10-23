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

### Ejemplo contable de la sección 2.2

Reproduce el ejemplo del enunciado (saldo inicial 1.000,00; ingreso de 800,00; gasto de 500,00 corregido a 50,00) y comprueba que el saldo final es 1.750,00:

```bash
cargo test -p dominio --test ejemplo_contable_1750
```

El mismo ejemplo también se prueba a través de los comandos Tauri, que es lo que usa la interfaz:

```bash
cargo test -p cliente_cuentas_claras registra_corrige_y_el_detalle
```

Para verlo en la aplicación, con `npm run tauri dev` crea la cuenta "Billetera dólares" en USD con saldo inicial `1000`, registra un ingreso de `800` (Salario) y un gasto de `500` (Alimentación), y en el detalle de la cuenta usa **Corregir** sobre el gasto con monto correcto `50`. El saldo queda en **$ 1.750,00**, el gasto queda marcado como corregido y el ajuste de **+$ 450,00** indica a qué movimiento corrige.

### Contratos de almacenamiento

Verifica que el almacén en memoria y el de SQLite guardan y leen igual los eventos, y que al cerrar y reabrir la base los movimientos, las marcas de corregido y los saldos siguen idénticos:

```bash
cargo test -p infraestructura contratos_almacen
```

### Prueba de autonomía (sección 2.5)

La aplicación funciona sin internet y sin el servidor: ningún movimiento ni saldo se envía a la red (el servidor solo responde al `ping`). La prueba automática registra movimientos en dos monedas, corrige uno, cierra la base y la reabre, y comprueba que "Mis cuentas" y el detalle de cada cuenta son idénticos:

```bash
cargo test -p cliente_cuentas_claras prueba_de_autonomia
```

Para hacerla a mano en la demostración:

1. Con `npm run tauri dev`, registra movimientos y corrige al menos uno. Anota los saldos de "Mis cuentas" y revisa el detalle de cada cuenta.
2. Cierra la aplicación.
3. Apaga el servidor (`Ctrl+C` en su terminal) y desactiva la red (Wi-Fi y cable).
4. Vuelve a abrirla con `npm run tauri dev` (en modo desarrollo la interfaz se sirve desde la propia máquina, no desde internet).
5. Comprueba que los saldos, los movimientos, la marca de corregido y los ajustes son exactamente los mismos, y que se puede seguir registrando y corrigiendo.
