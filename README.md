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

Comprueba las herramientas instaladas:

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

La primera ejecución descarga las dependencias declaradas en `Cargo.toml` y compila el servidor. Cuando aparezca el mensaje `Servidor ejecutándose en http://0.0.0.0:8000` (Entrega 10: el servidor escucha en todas las interfaces, puerto configurable por la variable `PORT`), el servidor está listo. Mantén esa terminal abierta.

#### Verificación

En un navegador o en otra terminal, visita estas direcciones:

- `http://127.0.0.1:8000/` muestra `API de Cuentas Claras`.
- `http://127.0.0.1:8000/ping` devuelve un JSON indicando que el servidor está activo.

También puedes probarlos desde otra terminal con `curl`:

```bash
curl http://127.0.0.1:8000/
curl http://127.0.0.1:8000/ping
```

### Configuración local de Postgres y autenticación

El contrato de las rutas está en [`servidor/openapi.yaml`](servidor/openapi.yaml). Para iniciar Postgres local y cargar `DATABASE_URL`:

```bash
cd servidor
cp .env.example .env
docker compose up -d
set -a
. ./.env
set +a
cd ..
```

Configura `JWT_SECRETO` (mínimo 32 caracteres) y, opcionalmente, `JWT_VIGENCIA_MINUTOS` (60 por defecto) en el entorno; no guardes secretos reales en Git.

Pruebas HTTP en memoria (no requieren Postgres):

```bash
cargo test -p serv_cuentas_claras pruebas_http
```

Suite del servidor, incluidas las pruebas Postgres:

```bash
DATABASE_URL='postgres://cuentas_claras:cuentas_claras@localhost:5432/cuentas_claras' \
cargo test -p serv_cuentas_claras -- --test-threads=1
```

Estas pruebas limpian `usuarios`: usa solo la base local. Para detener Postgres, ejecuta `cd servidor && docker compose stop`.

## Cliente

El cliente está hecho con Next.js y React. Se puede ejecutar en el navegador durante el desarrollo o, de forma opcional, como aplicación de escritorio mediante Tauri.

Desde la raíz del repositorio:

```bash
cd cliente
```

Instala las dependencias y ejecuta la interfaz:

```bash
npm ci
npm run tauri dev
```

La primera ejecución de `npm ci` descarga las dependencias del proyecto y puede tardar unos minutos. Para verificar una compilación de producción, puedes ejecutar `npm run build`; no es necesario para iniciar el modo de desarrollo.

### A qué servidor se conecta

- `SERVER_URL` al ejecutar gana siempre (por ejemplo `SERVER_URL=http://127.0.0.1:8000 npm run tauri dev`).
- `CUENTAS_CLARAS_SERVIDOR` al compilar queda fija dentro del ejecutable. Es la que usa el release.
- Sin ninguna, `tauri dev` usa `http://127.0.0.1:8000` y `tauri build` usa el servidor de Render (`https://cuentas-claras-servidor-qv0n.onrender.com`).

El servidor de Render se duerme sin tráfico y la primera petición puede tardar cerca de un minuto; la app espera hasta 70 s antes de dar error. "Acerca de" muestra la URL que usa esta compilación y tiene un botón para probar la conexión.

## Base de datos local

La aplicación de escritorio crea el archivo `cuentas-claras.db` en el directorio de datos de la aplicación. Tauri determina ese directorio según el sistema operativo y el identificador `com.vibecoders.cuentasclaras`:

- **Windows:** `%APPDATA%\com.vibecoders.cuentasclaras\cuentas-claras.db` (normalmente dentro de `C:\Users\<usuario>\AppData\Roaming`).
- **Linux:** `$XDG_DATA_HOME/com.vibecoders.cuentasclaras/cuentas-claras.db`; si `XDG_DATA_HOME` no está definido, `~/.local/share/com.vibecoders.cuentasclaras/cuentas-claras.db`.

La carpeta se crea automáticamente al iniciar la aplicación. En desarrollo, la ruta completa también aparece en el log con el prefijo `Base de datos:`.

## Dos instancias para probar la sincronización del libro (Entrega 8)

Para probar la sincronización por Git o por carpeta compartida (ver
[docs/guia-sincronizar-libro.md](docs/guia-sincronizar-libro.md)) hace falta
simular dos dispositivos del mismo usuario en la misma máquina. Cada
instancia necesita su propio directorio de datos (para no compartir el
mismo `cuentas-claras.db`) y su propio nombre de dispositivo (para que el
orden determinista del libro pueda distinguirlos).

La app lee dos variables de entorno al arrancar:

- `CUENTAS_CLARAS_DATOS`: carpeta de datos de la instancia. Ahí quedan la
  base, `device_id.txt` y la copia local del repositorio Git. Sin ella se
  usa la carpeta de datos normal de Tauri.
- `CUENTAS_CLARAS_DISPOSITIVO`: nombre del dispositivo. Solo admite letras,
  números, `-`, `_` y `.`, porque es el nombre de su carpeta en el destino.
  Se guarda en `device_id.txt`, así que la instancia sigue siendo el mismo
  dispositivo aunque después se abra sin la variable.

```bash
# Terminal 1 — "dispositivo-laptop"
CUENTAS_CLARAS_DATOS=/tmp/cuentas-claras-dispositivo-1 \
CUENTAS_CLARAS_DISPOSITIVO=dispositivo-laptop \
npm run tauri dev

# Terminal 2 — "dispositivo-escritorio"
CUENTAS_CLARAS_DATOS=/tmp/cuentas-claras-dispositivo-2 \
CUENTAS_CLARAS_DISPOSITIVO=dispositivo-escritorio \
npm run tauri dev
```

La frase de paso y las credenciales de Git se guardan en el keyring del
sistema, en un servicio por dispositivo
(`com.vibecoders.cuentasclaras.sincronizacion-libro.<dispositivo>`): las dos
instancias no se pisan la frase ni las credenciales.

En WSL, el keyring del sistema suele no estar disponible sin un servicio de
secretos activo. Si no lo tienes, usa Windows directamente para esta
prueba, o el mismo plan de respaldo de la Entrega 5 (archivo local, ver
`docs/deuda-tecnica.md`).

Con las dos instancias abiertas, registra movimientos en una sin
conexión, configura el mismo destino (Git o carpeta) en ambas con la misma
frase, y sincroniza cada una por separado — en cualquier orden. Al final,
ambas deben terminar con los mismos eventos y los mismos saldos.

## Ejercicio 2.3: patrimonio consolidado

El ejemplo se implementó como una prueba de integración en memoria y también puede reproducirse desde la aplicación. Se usan estas cuentas: efectivo de **88.700,00 VES**, banco de **200,00 USD** y billetera de **50,00 USDT**; junto con las tasas **USD → VES = 887,00** (BCV) y **USDT → VES = 1.000,00** (casa de cambio).

Con VES como moneda base, el patrimonio consolidado esperado es **316.100,00 VES**. Al cambiar la base a USD, los saldos y subtotales por moneda se conservan, pero no se presenta un total porque falta convertir USDT a USD; la tasa USD → VES se usa en sentido inverso para convertir los bolívares. Al registrar **USDT → USD = 1,00**, el total pasa a **350,00 USD**.

Para reproducir el escenario manualmente, crea las tres cuentas y registra las tasas indicadas en la sección **Tasas**. Consulta una fecha en la que las cuentas ya existan y las tasas sean vigentes. En una base de datos recién creada, una consulta anterior a la creación de las cuentas no las incluirá.

## Pruebas y validación

Desde la raíz del repositorio:

```bash
cargo test --workspace
```

Pruebas enfocadas para la Entrega 4:

```bash
# Reproduce los escenarios del ejemplo 2.3 en memoria.
cargo test -p aplicacion --test ejemplo_patrimonio_23

# Reglas de tasas, conversiones, INV-02, tasa vigente, inversa y redondeo final.
cargo test -p dominio cambio::tasa::tests

# Contratos de almacenamiento y persistencia SQLite al cerrar y reabrir.
cargo test -p infraestructura contratos_almacen

# Prueba de autonomía: cerrar y reabrir conserva los datos sin depender del servidor.
cargo test -p cliente_cuentas_claras prueba_de_autonomia
```

Banco de 50.000 movimientos (Entrega 9): mide el tiempo de las consultas de
categorías/presupuestos sobre SQLite (historial de la sugerencia, avance del
mes, informe anual, estado de cuenta). No corre con `cargo test` normal
porque tarda; se corre a mano, en modo release para que el tiempo medido sea
real:

```bash
cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000_movimientos_rinde_bien
```

Banco de 50.000 movimientos (Entrega 10): mide los informes reales de
`aplicacion` (gasto por categoría anual y mensual con límites, que sí
existen) y documenta, con una medición explícita, qué le falta todavía a
Jose para el patrimonio con evolución de 12 meses y para la evolución
mensual de ingresos/gastos/neto (ver el propio test para el detalle).
También corre en modo release:

```bash
cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000_movimientos_informes_anuales_entrega_10
```

