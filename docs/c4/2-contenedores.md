# C4 nivel 2 — Contenedores

Qué corre dentro de cada pieza desplegable. La app es un solo proceso de Tauri, el mismo en escritorio y en Android, con dos partes que se hablan por `invoke()`: la interfaz web y el núcleo en Rust. El servidor es una API en Rust con su base Postgres.

```mermaid
flowchart TB
    usuario["<b>Usuario</b><br/>[Persona]"]

    subgraph app_sg["App [Pieza desplegable: proceso de Tauri 2 en Windows, Linux o Android]"]
        interfaz["<b>Interfaz</b><br/>[Contenedor: Next.js 16, React 19, Tailwind 4]<br/>Export estático que corre en el WebView del sistema.<br/>Muestra y formatea; no calcula saldos,<br/>conversiones ni divisiones."]
        nucleo["<b>Núcleo de la app</b><br/>[Contenedor: Rust]<br/>Comandos Tauri, casos de uso y reglas del dominio.<br/>Adaptadores de SQLite, red, Git y secretos.<br/>Sincroniza con el servidor en segundo plano."]
        base_local[("<b>Base local</b><br/>[Contenedor: SQLite, cuentas-claras.db]<br/>Libro de eventos inmutable, cola de gastos<br/>de grupo y estado de las sincronizaciones")]
    end

    subgraph servidor_sg["Servidor social [Pieza desplegable: imagen Docker]"]
        api["<b>API del servidor</b><br/>[Contenedor: Rust, Axum]<br/>Rutas REST, casos de uso sociales,<br/>división de gastos, JWT y Argon2"]
        base_servidor[("<b>Base del servidor</b><br/>[Contenedor: PostgreSQL en Neon]<br/>Usuarios, amistades, grupos, gastos de grupo<br/>y registro de cambios")]
    end

    destino["<b>Destino de sincronización</b><br/>[Sistema externo]<br/>Repositorio Git o carpeta compartida"]
    secretos["<b>Almacén de secretos del sistema</b><br/>[Sistema externo]"]

    usuario -->|"Usa [ventana de la app]"| interfaz
    interfaz -->|"Llama comandos con invoke() y recibe<br/>DTOs con montos como texto [IPC de Tauri]"| nucleo
    nucleo -->|"Agrega y lee eventos [rusqlite]"| base_local
    nucleo -->|"Sesión, amistades, grupos, gastos de grupo<br/>y GET /cambios [JSON sobre HTTPS, token JWT]"| api
    api -->|"Lee y escribe [sqlx, TLS]"| base_servidor
    nucleo -->|"Sube y trae lotes cifrados<br/>[git2 o sistema de archivos;<br/>sin Git en Android]"| destino
    nucleo -->|"Guarda y lee secretos<br/>[keyring; en Android, keyring-core<br/>con el Android Keystore]"| secretos

    classDef persona fill:#08427b,stroke:#052e56,color:#ffffff
    classDef contenedor fill:#1168bd,stroke:#0b4884,color:#ffffff
    classDef externo fill:#999999,stroke:#6b6b6b,color:#ffffff
    class usuario persona
    class interfaz,nucleo,base_local,api,base_servidor contenedor
    class destino,secretos externo
    style app_sg fill:none,stroke:#444444,stroke-dasharray:5 5
    style servidor_sg fill:none,stroke:#444444,stroke-dasharray:5 5
```

## Contenedores

| Contenedor | Tecnología | Responsabilidad | Código | ADR |
|---|---|---|---|---|
| Interfaz | Next.js 16 con `output: "export"`, React 19, Tailwind 4, Recharts | Pantallas, formato y validación de forma (campo vacío). Pide al núcleo cualquier cálculo, incluso las vistas previas. | `cliente/src` | 0007, 0008 |
| Núcleo de la app | Rust: Tauri 2, `rusqlite`, `reqwest`, `git2`, `keyring` (en Android, `keyring-core` con `android-native-keyring-store`) | Comandos finos que llaman casos de uso; la raíz de composición elige los adaptadores reales. | `cliente/src-tauri`, `crates/*` | 0001, 0008, 0009 |
| Base local | SQLite (`bundled`, sin depender del sistema) | El libro como eventos que no se editan ni se borran, más el estado de sincronización. | `crates/infraestructura/src/sqlite_eventos.rs` | 0011 |
| API del servidor | Rust: Axum, `sqlx`, Argon2, JWT | Autenticación, amistades, grupos y gastos de grupo. Calcula las partes con el crate `division`, el mismo que usa la app para la vista previa. | `servidor/src` | 0002, 0005, 0010 |
| Base del servidor | PostgreSQL administrado por Neon | Datos sociales. Las migraciones de `servidor/migrations` se aplican solas al arrancar la API. | `servidor/migrations` | 0002, 0005 |

## Tablas principales

**Base local (SQLite):**

| Tabla | Para qué |
|---|---|
| `eventos` | El libro: cada cambio es un evento inmutable con su tipo, fecha de registro y dispositivo. Los saldos e informes se calculan a partir de aquí. |
| `cola_gastos` | Gastos de grupo registrados sin conexión, pendientes de enviar, con su `Idempotency-Key`. |
| `estado_sincronizacion` | Cursor de `GET /cambios`: hasta dónde llegó la bajada del servidor. |
| `cuenta_por_grupo`, `pendientes_de_aplicar` | En qué cuenta se aplican las partes de cada grupo, y las partes que llegaron antes de elegirla. |
| `sync_libro_*` | Destino configurado, lotes ya leídos y eventos ya enviados de la sincronización del libro entre dispositivos. |

**Base del servidor (PostgreSQL):**

| Tabla | Para qué |
|---|---|
| `usuarios` | Cuentas de usuario, con la contraseña como hash Argon2. |
| `amistades` | Invitaciones y amistades aceptadas. |
| `grupos`, `miembros_grupo` | Grupos y quién pertenece a cada uno. |
| `gastos_grupo`, `partes_gasto` | Cada gasto de grupo y la parte que le toca a cada miembro. |
| `registro_cambios` | Lo que cada usuario debe bajar con `GET /cambios`. |
| `claves_idempotencia` | Las `Idempotency-Key` ya vistas, para que reenviar un gasto no lo duplique. |

El servidor no tiene tablas de cuentas, movimientos, saldos ni tasas (INV-16).
