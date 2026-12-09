# C4 nivel 3 — Componentes

Las piezas de los dos contenedores con lógica: el núcleo de la app y la API del servidor. Los dos siguen la arquitectura hexagonal de la ADR 0009: los casos de uso solo conocen **puertos** (traits) y los adaptadores los implementan. Así las reglas se prueban sin SQLite, sin red y sin Tauri.

## Núcleo de la app

```mermaid
flowchart TB
    interfaz["<b>Interfaz</b><br/>[Contenedor: Next.js]"]

    subgraph nucleo_sg["Núcleo de la app [Contenedor: Rust, proceso de Tauri]"]
        composicion["<b>Raíz de composición</b><br/>[Componente: composicion.rs]<br/>Elige los adaptadores reales<br/>y los arma al iniciar"]
        comandos["<b>Comandos Tauri</b><br/>[Componente: src-tauri/src/commands]<br/>Cuentas, movimientos, categorías, presupuestos,<br/>tasas, informes, libro, sesión, social y sincronización.<br/>Finos: parámetros, caso de uso, DTO."]
        casos_uso["<b>Casos de uso</b><br/>[Componente: crate aplicacion]<br/>Registrar y corregir movimientos, presupuestos,<br/>patrimonio, AplicarCambios, SincronizarLibro, sesión.<br/>Solo conocen puertos."]
        dominio["<b>Dominio</b><br/>[Componente: crate dominio]<br/>Montos decimales, monedas, tasas, cuentas,<br/>movimientos, ajustes, categorías,<br/>presupuestos y eventos"]
        division["<b>División</b><br/>[Componente: crate division]<br/>Vista previa de las partes de un gasto<br/>de grupo, con el código del servidor"]
        sugerencia["<b>Sugerencia</b><br/>[Componente: crate sugerencia]<br/>Categoría sugerida a partir de la nota,<br/>sin salir del dispositivo"]
        cifrado["<b>Cifrado</b><br/>[Componente: crate cifrado]<br/>Cifra exportaciones y lotes del libro<br/>con la frase de paso"]
        sync_servidor["<b>Sincronización con el servidor</b><br/>[Componente: src-tauri/src/sincronizacion]<br/>Envía la cola de gastos de grupo y trae<br/>GET /cambios. Al abrir, cada 5 minutos<br/>y al volver la conexión."]
        almacen["<b>Almacén de eventos</b><br/>[Componente: AlmacenEventosSqlite]<br/>Puertos AlmacenEventos y<br/>AlmacenSincronizacionLibro"]
        transportes["<b>Transportes del libro</b><br/>[Componente: TransporteGit, TransporteCarpeta]<br/>Puerto TransporteSincronizacion"]
        cliente_social["<b>Cliente social</b><br/>[Componente: ClienteSocialHttp, reqwest]<br/>Puerto ClienteSocial"]
        secretos_ad["<b>Adaptadores de secretos</b><br/>[Componente: AlmacenSesionKeyring,<br/>SecretosSincronizacionKeyring]"]
        sistema["<b>Adaptadores del sistema</b><br/>[Componente: RelojSistema, GeneradorIdsUuid,<br/>IdentificadorDispositivoArchivo]"]
    end

    base_local[("<b>Base local</b><br/>[Contenedor: SQLite]")]
    api["<b>API del servidor</b><br/>[Contenedor: Rust, Axum]"]
    destino["<b>Destino de sincronización</b><br/>[Sistema externo]"]
    secretos["<b>Almacén de secretos del sistema</b><br/>[Sistema externo]"]

    interfaz -->|"invoke() [IPC de Tauri]"| comandos
    composicion -.->|"Arma e inyecta"| comandos
    comandos -->|"Llama"| casos_uso
    comandos -->|"Vista previa"| division
    comandos -->|"Al escribir la nota"| sugerencia
    comandos -->|"Sincronizar ahora"| sync_servidor
    casos_uso -->|"Usa sus reglas"| dominio
    casos_uso -->|"Puerto CifradorLibro"| cifrado
    casos_uso -->|"Puertos AlmacenEventos y<br/>AlmacenSincronizacionLibro"| almacen
    casos_uso -->|"Puerto TransporteSincronizacion"| transportes
    casos_uso -->|"Puerto ClienteSocial"| cliente_social
    casos_uso -->|"Puerto AlmacenSesion"| secretos_ad
    casos_uso -->|"Puertos Reloj, GeneradorIds<br/>e IdentificadorDispositivo"| sistema
    sync_servidor -->|"Entrega cada lote a AplicarCambios"| casos_uso
    almacen -->|"[rusqlite]"| base_local
    sync_servidor -->|"Cola y cursor [rusqlite]"| base_local
    transportes -->|"Lotes cifrados [git2 o archivos]"| destino
    cliente_social -->|"Sesión, amistades y grupos<br/>[JSON sobre HTTPS]"| api
    sync_servidor -->|"Gastos con Idempotency-Key<br/>y GET /cambios [JSON sobre HTTPS]"| api
    secretos_ad -->|"[keyring]"| secretos

    classDef componente fill:#85bbf0,stroke:#5d82a8,color:#000000
    classDef contenedor fill:#1168bd,stroke:#0b4884,color:#ffffff
    classDef externo fill:#999999,stroke:#6b6b6b,color:#ffffff
    class composicion,comandos,casos_uso,dominio,division,sugerencia,cifrado,sync_servidor,almacen,transportes,cliente_social,secretos_ad,sistema componente
    class interfaz,base_local,api contenedor
    class destino,secretos externo
    style nucleo_sg fill:none,stroke:#444444,stroke-dasharray:5 5
```

| Componente | Dónde | Qué hace |
|---|---|---|
| Raíz de composición | `cliente/src-tauri/src/composicion.rs` | El único lugar que elige las implementaciones reales de los puertos. Abre la base, el identificador del dispositivo y el cliente HTTP al iniciar la app. |
| Comandos Tauri | `cliente/src-tauri/src/commands` | La frontera con la interfaz: reciben parámetros, llaman un caso de uso y devuelven un DTO con los montos como texto. Los errores salen como `campo` y `mensaje`. |
| Casos de uso | `crates/aplicacion/src/casos_uso` | Una operación de negocio cada uno. Reciben los puertos como parámetros; en las pruebas reciben los falsos de `aplicacion/src/fakes`. |
| Dominio | `crates/dominio` | Las reglas: aritmética decimal exacta, saldos, ajustes, categorías de dos niveles, presupuestos y los eventos del libro. No depende de nada externo. |
| División, Sugerencia, Cifrado | `crates/division`, `crates/sugerencia`, `crates/cifrado` | Funciones puras aparte. `division` es el mismo crate que usa el servidor, así que la vista previa no puede diferir del cálculo que vale. |
| Sincronización con el servidor | `cliente/src-tauri/src/sincronizacion` | Primero envía la cola de gastos de grupo, en orden; después pide `GET /cambios` en bucle. Cada lote y el nuevo cursor se guardan en una sola transacción. Un 401 detiene todo y pide iniciar sesión. |
| Almacén de eventos | `crates/infraestructura/src/sqlite_eventos.rs` | Guarda y lee eventos, con migraciones al abrir. Nunca actualiza ni borra un evento. |
| Transportes del libro | `crates/infraestructura/src/transporte_git.rs`, `transporte_carpeta.rs` | Publican y traen lotes cifrados. Cada dispositivo escribe solo en su carpeta, así que no hay conflictos. En Android no se usa `TransporteGit`. |
| Cliente social | `cliente/src-tauri/src/adaptadores/cliente_social_http.rs` | Registro, inicio de sesión, amistades y grupos contra la API. |
| Adaptadores de secretos | `cliente/src-tauri/src/adaptadores` | El token de sesión, la frase de paso y las credenciales de Git, en el almacén del sistema. En Android usan `keyring-core` con `android-native-keyring-store`, que guarda los secretos cifrados con el Android Keystore. |

## API del servidor

```mermaid
flowchart TB
    nucleo["<b>Núcleo de la app</b><br/>[Contenedor: Rust]"]

    subgraph api_sg["API del servidor [Contenedor: Rust, Axum]"]
        arranque["<b>Arranque y composición</b><br/>[Componente: main.rs, configuracion.rs]<br/>Lee PORT, DATABASE_URL y JWT_SECRETO,<br/>conecta el pool y arma los adaptadores"]
        registro["<b>Registro de peticiones</b><br/>[Componente: capa de Axum]<br/>Método, ruta y cuerpo,<br/>sin contraseñas ni tokens"]
        rutas["<b>Rutas HTTP</b><br/>[Componente: servidor/src/routes]<br/>/usuarios, /sesiones, /amistades, /grupos,<br/>/cambios y /ping. Traducen JSON a casos<br/>de uso y errores a un formato único."]
        autenticacion["<b>Autenticación</b><br/>[Componente: extractor UsuarioAutenticado]<br/>Exige un token Bearer válido<br/>en las rutas protegidas"]
        casos_uso["<b>Casos de uso</b><br/>[Componente: servidor/src/aplicacion]<br/>Registrar usuario, iniciar sesión, amistades,<br/>grupos e invitaciones, registrar gasto de grupo,<br/>obtener cambios. Solo conocen puertos."]
        dominio["<b>Dominio del servidor</b><br/>[Componente: servidor/src/dominio]<br/>Usuario, grupo y gasto de grupo"]
        division["<b>División</b><br/>[Componente: crate division]<br/>Calcula las partes de cada gasto:<br/>este es el resultado que vale"]
        repos["<b>Repositorios Postgres</b><br/>[Componente: servidor/src/infraestructura, sqlx]<br/>Usuarios, amistades, grupos, miembros,<br/>gastos y registro de cambios"]
        seguridad["<b>Hasher y emisor de tokens</b><br/>[Componente: Argon2 y JWT]<br/>Puertos HasherContrasenas y EmisorTokens"]
    end

    base_servidor[("<b>Base del servidor</b><br/>[Contenedor: PostgreSQL en Neon]")]

    nucleo -->|"JSON sobre HTTPS"| registro
    registro -->|"Pasa la petición"| rutas
    arranque -.->|"Arma el estado del servidor"| rutas
    rutas -->|"Rutas protegidas"| autenticacion
    autenticacion -->|"Valida el token"| seguridad
    rutas -->|"Llama"| casos_uso
    casos_uso -->|"Usa sus reglas"| dominio
    casos_uso -->|"Divide el gasto"| division
    casos_uso -->|"Puertos Repositorio*"| repos
    casos_uso -->|"Puertos HasherContrasenas<br/>y EmisorTokens"| seguridad
    repos -->|"[sqlx, TLS]"| base_servidor

    classDef componente fill:#85bbf0,stroke:#5d82a8,color:#000000
    classDef contenedor fill:#1168bd,stroke:#0b4884,color:#ffffff
    class arranque,registro,rutas,autenticacion,casos_uso,dominio,division,repos,seguridad componente
    class nucleo,base_servidor contenedor
    style api_sg fill:none,stroke:#444444,stroke-dasharray:5 5
```

| Componente | Dónde | Qué hace |
|---|---|---|
| Arranque y composición | `servidor/src/main.rs`, `configuracion.rs` | Lee el entorno, conecta a Postgres con una espera generosa por si Neon está dormido, aplica las migraciones y arma el estado con los adaptadores reales. |
| Registro de peticiones | `servidor/src/routes/registro_peticiones.rs` | Escribe en el log cada petición sin encabezados, así el token nunca aparece. |
| Rutas HTTP | `servidor/src/routes` | Un archivo por recurso. Devuelven los errores con `codigo`, `mensaje` y, si aplica, `campo`. |
| Autenticación | `servidor/src/routes/autenticacion.rs` | Si el handler recibe `UsuarioAutenticado`, el token existe, es Bearer, es válido y no venció. |
| Casos de uso | `servidor/src/aplicacion/casos_uso` | Las operaciones sociales, incluida la autorización por grupo. Se prueban con los falsos de `aplicacion/fakes*.rs`. |
| División | `crates/division` | El reparto según la regla: partes iguales, porcentajes o montos. Los céntimos que sobran al truncar se reparten para que las partes sumen exactamente el monto. |
| Repositorios Postgres | `servidor/src/infraestructura` | Un adaptador por puerto `Repositorio*`. El registro de cambios solo crece, como el libro local. |
| Hasher y emisor de tokens | `servidor/src/infraestructura/hasher_argon2.rs`, `emisor_tokens_jwt.rs` | Las contraseñas se guardan como hash Argon2; la sesión es un JWT firmado con `JWT_SECRETO`. |

## Interfaz

La interfaz no tiene lógica de negocio, así que no tiene un diagrama propio. Tiene dos partes: las pantallas, en `cliente/src/app` (una carpeta por ruta), y los servicios, en `cliente/src/services`. Cada servicio envuelve los `invoke()` de un tema, por ejemplo `movimientosService.ts` o `informesService.ts`.
