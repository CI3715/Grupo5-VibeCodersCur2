# Manual de Instalación — Cuentas Claras

Este manual explica cómo descargar, instalar, actualizar y desinstalar Cuentas Claras en Windows y Linux, y dónde quedan tus datos en cada sistema. Para usar la aplicación una vez instalada, ver el [Manual de Usuario](manual-usuario.md).

No necesitas instalar Rust, Node, bases de datos ni ningún otro programa: el instalador trae todo lo que la aplicación usa (RNF-12).

---

## 1. Qué descargar

Las versiones se publican en la página de *Releases* del repositorio:
<https://github.com/CI3715/Grupo5-VibeCodersCur2/releases>

Cada versión (por ejemplo, `v0.1.0`) trae estos archivos:

| Archivo | Para qué sirve |
|---|---|
| `cuentas-claras-<versión>-windows-x64.msi` | Instalador para Windows 10 y 11 de 64 bits. |
| `cuentas-claras-<versión>-linux-x64.deb` | Paquete para Ubuntu 22.04 o posterior, Debian 12 o posterior y derivadas (Linux Mint, Pop!_OS…), de 64 bits. |
| `SHA256SUMS.txt` | Suma SHA-256 de cada instalador, para comprobar que la descarga está completa y no fue alterada. |
| `LICENSE` | Licencia de Cuentas Claras (MIT). |
| `THIRD-PARTY-NOTICES` | Licencias de los componentes de terceros que incluyen los instaladores. |

Los dos instaladores de una versión se generan automáticamente desde el mismo *commit*, a partir de la etiqueta de versión.

**Android:** no hay instalador para teléfono. El proyecto se entrega como aplicación de escritorio para Windows y Linux; el `.apk` no forma parte de esta entrega (ver `docs/deuda-tecnica.md`).

---

## 2. Comprobar la descarga (SHA-256)

Descarga el instalador y `SHA256SUMS.txt` en la misma carpeta, y compara las sumas antes de instalar.

**Windows (PowerShell):**
```powershell
Get-FileHash .\cuentas-claras-0.1.0-windows-x64.msi -Algorithm SHA256
```
El valor de `Hash` debe ser igual al que aparece junto al `.msi` en `SHA256SUMS.txt` (PowerShell lo muestra en mayúsculas; la comparación no distingue mayúsculas).

**Linux:**
```sh
sha256sum -c SHA256SUMS.txt --ignore-missing
```
Debe responder `OK` para el archivo descargado. Si dice `FAILED`, borra el archivo y descárgalo de nuevo.

---

## 3. Windows

### 3.1 Instalar

1. Haz doble clic en `cuentas-claras-<versión>-windows-x64.msi`.
2. **Aviso de SmartScreen.** Windows puede mostrar *"Windows protegió su PC"*. Aparece porque el instalador no está firmado con un certificado de firma de código comercial, no porque se haya detectado un problema. Si comprobaste la suma SHA-256 (sección 2), pulsa **Más información** y después **Ejecutar de todas formas**.
3. Sigue los pasos del asistente hasta **Instalar**. Windows pide permiso de administrador porque la aplicación se instala para todos los usuarios del equipo, en `C:\Program Files\Cuentas Claras\`.
4. La interfaz usa **Microsoft Edge WebView2**, que ya viene en Windows 11 y en Windows 10 actualizado. Si el equipo no lo tiene, el instalador lo descarga e instala: en ese caso necesita conexión a internet durante la instalación.
5. Abre **Cuentas Claras** desde el menú Inicio.

Para confirmar la versión instalada, abre **☰ → Acerca de**.

### 3.2 Dónde se guardan tus datos

| Qué | Dónde |
|---|---|
| Tu libro (cuentas, movimientos, presupuestos…) | `%APPDATA%\com.vibecoders.cuentasclaras\cuentas-claras.db` |
| Identificador de este dispositivo | `%APPDATA%\com.vibecoders.cuentasclaras\device_id.txt` |
| Copia local de la sincronización por Git (solo si la configuraste) | `%APPDATA%\com.vibecoders.cuentasclaras\sincronizacion-libro\` |
| Caché de la interfaz (se puede borrar) | `%LOCALAPPDATA%\com.vibecoders.cuentasclaras\` |
| Sesión, frase de paso y credenciales de sincronización | **Administrador de credenciales** de Windows → *Credenciales de Windows*, entradas cuyo nombre contiene `com.vibecoders.cuentasclaras` (por ejemplo, `sesion.com.vibecoders.cuentasclaras`) |

`%APPDATA%` suele ser `C:\Users\<tu usuario>\AppData\Roaming`. Para abrir la carpeta, escribe `%APPDATA%\com.vibecoders.cuentasclaras` en la barra de direcciones del Explorador de archivos.

Los secretos nunca se guardan en la base de datos ni en archivos: solo en el almacén de credenciales del sistema.

### 3.3 Actualizar a una versión nueva

Descarga el `.msi` de la versión nueva e instálalo encima, sin desinstalar la anterior. El instalador reemplaza el programa y **no toca la carpeta de datos**, que es la misma en todas las versiones: al abrir la versión nueva, la aplicación actualiza la base a su formato nuevo y conserva todo tu libro. (Lo comprueba la prueba `migrar_una_base_de_entrega_8_no_cambia_saldos_ni_avance_de_presupuesto`, en `crates/infraestructura/src/sqlite_eventos.rs`: una base de una versión anterior se actualiza sin cambiar saldos ni el avance de los presupuestos.)

Recomendación: antes de actualizar, haz una copia con **☰ → Exportar libro** (ver el Manual de Usuario).

### 3.4 Desinstalar

Ve a **Configuración → Aplicaciones → Aplicaciones instaladas**, busca **Cuentas Claras** y pulsa **Desinstalar**.

Desinstalar **no borra tus datos**: si vuelves a instalar, encontrarás tu libro como lo dejaste. Para borrarlo todo, después de desinstalar:

1. Borra las carpetas `%APPDATA%\com.vibecoders.cuentasclaras` y `%LOCALAPPDATA%\com.vibecoders.cuentasclaras`.
2. En el **Administrador de credenciales**, elimina las entradas cuyo nombre contiene `com.vibecoders.cuentasclaras`.

> Borrar la carpeta de datos elimina el libro de forma definitiva. Solo se puede recuperar si tienes una copia exportada o si lo sincronizabas con otro dispositivo.

---

## 4. Linux (`.deb`)

### 4.1 Instalar

Desde una terminal, en la carpeta donde descargaste el paquete:

```sh
sudo apt install ./cuentas-claras-0.1.0-linux-x64.deb
```

El `./` es necesario para que `apt` instale el archivo y no busque el paquete en internet. `apt` instala también las bibliotecas del sistema que la aplicación necesita (`libwebkit2gtk-4.1-0` y `libgtk-3-0`).

También puedes abrir el `.deb` con doble clic, en el Centro de software de tu distribución.

Abre **Cuentas Claras** desde el menú de aplicaciones, o con el comando `cliente_cuentas_claras` en la terminal.

### 4.2 Dónde se guardan tus datos

| Qué | Dónde |
|---|---|
| Tu libro | `~/.local/share/com.vibecoders.cuentasclaras/cuentas-claras.db` |
| Identificador de este dispositivo | `~/.local/share/com.vibecoders.cuentasclaras/device_id.txt` |
| Copia local de la sincronización por Git (solo si la configuraste) | `~/.local/share/com.vibecoders.cuentasclaras/sincronizacion-libro/` |
| Caché de la interfaz (se puede borrar) | El resto de archivos y carpetas de `~/.local/share/com.vibecoders.cuentasclaras/` |
| Sesión, frase de paso y credenciales de sincronización | El almacén de secretos del escritorio (*Secret Service*): GNOME Keyring o KWallet. Se ven con la aplicación **Contraseñas y claves** (Seahorse) o KWalletManager, con nombres como `keyring:sesion@com.vibecoders.cuentasclaras`. |

Si tienes definida la variable `XDG_DATA_HOME`, la carpeta es `$XDG_DATA_HOME/com.vibecoders.cuentasclaras/`.

**Si tu escritorio no tiene almacén de secretos** (por ejemplo, un gestor de ventanas mínimo o WSL), las funciones personales funcionan igual, pero al iniciar sesión verás *"No se pudo guardar la sesión en el almacén seguro de este dispositivo."* y la sincronización no podrá guardar la frase de paso. Para resolverlo, instala y deja en ejecución GNOME Keyring:

```sh
sudo apt install gnome-keyring
```

### 4.3 Actualizar a una versión nueva

Instala el `.deb` nuevo con el mismo comando de la sección 4.1. `apt` reemplaza el programa y no toca tu carpeta personal: tu libro se conserva y se actualiza al abrir la aplicación.

### 4.4 Desinstalar

```sh
sudo apt remove cuentas-claras
```

Igual que en Windows, desinstalar **no borra tus datos**. Para borrarlo todo, elimina la carpeta `~/.local/share/com.vibecoders.cuentasclaras/` y, en **Contraseñas y claves**, las entradas cuyo nombre contiene `com.vibecoders.cuentasclaras`.

---

## 5. Conexión con el servidor

Las funciones personales (cuentas, movimientos, presupuestos, informes, exportar e importar) **no necesitan internet**. El servidor solo se usa para iniciar sesión, amigos y grupos.

Los instaladores ya vienen configurados con el servidor del proyecto (`https://cuentas-claras-servidor-qv0n.onrender.com`); no hay nada que configurar. La dirección se puede ver en **☰ → Acerca de**.

**La primera conexión puede tardar cerca de un minuto.** El servidor está en el plan gratuito de Render, que lo suspende cuando pasa un rato sin uso; la primera petición lo despierta. La aplicación espera hasta 70 segundos antes de dar el error. Si vas a usar las funciones sociales, puedes despertarlo antes con **☰ → Acerca de → Probar conexión con el servidor**.

---

## 6. Problemas frecuentes

| Síntoma | Causa y solución |
|---|---|
| Windows muestra *"Windows protegió su PC"* | El instalador no tiene firma comercial. Comprueba la suma SHA-256 y usa **Más información → Ejecutar de todas formas** (sección 3.1). |
| La instalación en Windows falla sin internet | Falta WebView2 y el instalador no pudo descargarlo. Conéctate a internet y vuelve a instalar. |
| *"No se pudo guardar la sesión en el almacén seguro de este dispositivo."* (Linux) | No hay almacén de secretos en ejecución. Instala GNOME Keyring (sección 4.2). |
| Iniciar sesión o abrir Grupos tarda casi un minuto | El servidor estaba suspendido. Es normal la primera vez; las siguientes peticiones son rápidas (sección 5). |
| *"Sin conexión con el servidor"* en Grupos | No hay internet o el servidor no responde. Puedes seguir usando la aplicación: los gastos de grupo quedan en cola y se envían cuando vuelve la conexión. |
