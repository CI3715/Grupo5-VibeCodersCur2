# C4 — Despliegue

Dónde corre cada contenedor del [nivel 2](2-contenedores.md) en producción. La app corre en la computadora o el teléfono de cada usuario; el servidor, en Render, y su base, en Neon. Los dos tienen plan gratuito y no piden tarjeta de crédito (RES-04, ADR 0005). Los instaladores salen de GitHub.

```mermaid
flowchart TB
    subgraph github["GitHub [Nodo: repositorio CI3715/Grupo5-VibeCodersCur2]"]
        repo["<b>Repositorio</b><br/>[Código fuente]<br/>Rama main y etiquetas de versión"]
        actions["<b>GitHub Actions</b><br/>[Nodo: release.yml]<br/>Compila el .msi en windows-2022, el .deb<br/>en ubuntu-22.04 y el .apk firmado en ubuntu-24.04,<br/>desde la misma etiqueta"]
        releases["<b>GitHub Releases</b><br/>[Nodo]<br/>Instaladores, SHA256SUMS.txt,<br/>LICENSE y THIRD-PARTY-NOTICES"]
    end

    subgraph equipo["Dispositivo del usuario [Nodo: Windows 10 u 11 x64, Ubuntu 22.04+ o Debian 12+ x64, o Android 7.0+ ARM64]"]
        subgraph instalada["Cuentas Claras instalada [Nodo: .msi en Program Files, .deb en /usr/bin o .apk]"]
            interfaz["<b>Interfaz</b><br/>[Contenedor: export estático de Next.js]<br/>Corre en WebView2 en Windows, en WebKitGTK<br/>en Linux y en el WebView del sistema en Android"]
            nucleo["<b>Núcleo de la app</b><br/>[Contenedor: binario Rust de Tauri]"]
        end
        base_local[("<b>Base local</b><br/>[Contenedor: SQLite]<br/>cuentas-claras.db en la carpeta<br/>de datos de la app")]
        secretos["<b>Almacén de secretos del sistema</b><br/>[Sistema externo]"]
    end

    subgraph render["Render [Nodo: plan gratuito, región Oregon]"]
        subgraph servicio["Servicio web [Nodo: contenedor Docker sobre debian bookworm-slim]"]
            api["<b>API del servidor</b><br/>[Contenedor: binario Rust, Axum]<br/>HTTPS en cuentas-claras-servidor-qv0n.onrender.com<br/>Chequeo de salud: GET /ping"]
        end
    end

    subgraph neon["Neon [Nodo: PostgreSQL administrado, plan gratuito]"]
        base_servidor[("<b>Base del servidor</b><br/>[Contenedor: PostgreSQL]")]
    end

    destino["<b>Destino de sincronización</b><br/>[Nodo externo: repositorio Git o carpeta compartida]"]

    repo -->|"Una etiqueta vX.Y.Z dispara el workflow"| actions
    actions -->|"Publica los archivos"| releases
    releases -->|"El usuario descarga e instala [HTTPS]"| instalada
    repo -->|"Render construye la imagen<br/>[render.yaml, servidor/Dockerfile]"| servicio
    interfaz -->|"invoke() [IPC de Tauri]"| nucleo
    nucleo -->|"[rusqlite]"| base_local
    nucleo -->|"[keyring]"| secretos
    nucleo -->|"JSON sobre HTTPS, token JWT"| api
    api -->|"Conexión directa con TLS<br/>[DATABASE_URL, sslmode=require]"| base_servidor
    nucleo -->|"Lotes cifrados [git2 o archivos;<br/>sin Git en Android]"| destino

    classDef contenedor fill:#1168bd,stroke:#0b4884,color:#ffffff
    classDef infraestructura fill:#ffffff,stroke:#444444,color:#222222
    classDef externo fill:#999999,stroke:#6b6b6b,color:#ffffff
    class interfaz,nucleo,base_local,api,base_servidor contenedor
    class repo,actions,releases infraestructura
    class secretos,destino externo
```

## Nodos

| Nodo | Qué corre ahí | Detalles |
|---|---|---|
| Dispositivo del usuario | La app instalada, la base local y el almacén de secretos | La carpeta de datos es `%APPDATA%\com.vibecoders.cuentasclaras` en Windows, `~/.local/share/com.vibecoders.cuentasclaras` en Linux y `/data/user/0/com.vibecoders.cuentasclaras`, privada de la app, en Android. No cambia entre versiones, así que actualizar conserva el libro; en Android, solo si el `.apk` nuevo tiene la misma firma. En Android, desinstalar borra los datos. Detalle por sistema en el [manual de instalación](../manuales/manual-instalacion.md). |
| Render | La API del servidor, en una imagen Docker | Render construye la imagen desde el repositorio con `render.yaml` y `servidor/Dockerfile` (compilación en dos etapas: `rust:1.90-slim` para compilar, `debian:bookworm-slim` para correr). El servidor escucha en el puerto que Render le da en `PORT`, y Render pone el HTTPS. |
| Neon | La base PostgreSQL del servidor | La API usa la cadena de conexión directa, no la del *pooler*, porque las migraciones de `sqlx` corren en cada arranque. |
| GitHub | El código, la compilación de los instaladores y su publicación | `release.yml` corre al empujar una etiqueta `v*`. La URL del servidor queda fija en el instalador al compilar (`CUENTAS_CLARAS_SERVIDOR`). El `.apk` de una etiqueta se firma con el certificado del equipo; en las pruebas de un PR, con una clave temporal que se descarta. |
| Destino de sincronización | Lo elige el usuario | Solo recibe lotes cifrados. Puede ser un repositorio en cualquier proveedor de Git o una carpeta que el usuario sincronice por su cuenta. |

## Configuración y secretos

| Valor | Dónde vive | Quién lo usa |
|---|---|---|
| `DATABASE_URL`, `JWT_SECRETO` | Variables del servicio en el panel de Render (`sync: false` en `render.yaml`); nunca en el repositorio | API del servidor |
| `JWT_VIGENCIA_MINUTOS` | `render.yaml` (60 minutos) | API del servidor |
| `PORT` | La define Render | API del servidor |
| `CUENTAS_CLARAS_SERVIDOR` | `release.yml`, al compilar los instaladores | Núcleo de la app |
| `ANDROID_KEY_BASE64`, `ANDROID_KEY_PASSWORD`, `ANDROID_KEY_ALIAS` | Secretos del repositorio en GitHub; solo se usan al compilar una etiqueta | Job `android` de `release.yml`, para firmar el `.apk` |
| Token de sesión, frase de paso, credenciales de Git | Almacén de secretos del sistema del usuario (en Android, cifrados con el Android Keystore) | Núcleo de la app |

## Arranque en frío

En el plan gratuito, Render suspende el servicio después de un rato sin tráfico, y Neon suspende la base por su cuenta. La primera petición después de eso puede tardar cerca de un minuto. Por eso la app espera hasta 70 segundos antes de dar el error, y `GET /ping` despierta la API sin tocar la base. Antes de una demo se llama primero a `/ping` y después a una ruta que use la base, como iniciar sesión (ver `docs/despliegue-servidor.md`).
