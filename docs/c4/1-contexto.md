# C4 nivel 1 — Contexto del sistema

Cuentas Claras tiene **dos piezas desplegables**: la app, que cada persona instala en su computadora (Windows o Linux) o en su teléfono Android, y el servidor social, que corre en internet. El libro personal vive solo en la app; el servidor solo conoce lo social (ADR 0010).

```mermaid
flowchart TB
    usuario["<b>Usuario</b><br/>[Persona]<br/>Lleva sus finanzas personales y<br/>comparte gastos con amigos"]
    amigo["<b>Amigo o miembro de grupo</b><br/>[Persona]<br/>Otra persona con su propia<br/>instalación de Cuentas Claras"]

    subgraph cuentas_claras["Cuentas Claras [Sistema de software]"]
        app["<b>App</b><br/>[Pieza desplegable: instalador .msi, .deb o .apk]<br/>Libro personal, presupuestos e informes.<br/>Funciona sin conexión y sin servidor."]
        servidor["<b>Servidor social</b><br/>[Pieza desplegable: servicio web en Render]<br/>Usuarios, amistades, grupos y gastos de grupo.<br/>Nunca recibe el libro personal."]
    end

    destino["<b>Destino de sincronización</b><br/>[Sistema externo]<br/>Repositorio Git o carpeta compartida<br/>(Syncthing, Dropbox, USB) del usuario"]
    secretos["<b>Almacén de secretos del sistema</b><br/>[Sistema externo]<br/>Administrador de credenciales de Windows,<br/>Secret Service en Linux o Android Keystore"]

    usuario -->|"Registra movimientos, consulta informes<br/>y comparte gastos"| app
    amigo -->|"Usa su propia copia de la app"| app
    app -->|"Sesión, amistades, grupos y gastos de grupo<br/>[JSON sobre HTTPS]"| servidor
    app -->|"Lotes cifrados del libro, para sus<br/>otros dispositivos [Git o archivos]"| destino
    app -->|"Token de sesión, frase de paso y<br/>credenciales de Git"| secretos

    classDef persona fill:#08427b,stroke:#052e56,color:#ffffff
    classDef pieza fill:#1168bd,stroke:#0b4884,color:#ffffff
    classDef externo fill:#999999,stroke:#6b6b6b,color:#ffffff
    class usuario,amigo persona
    class app,servidor pieza
    class destino,secretos externo
    style cuentas_claras fill:none,stroke:#444444,stroke-dasharray:5 5
```

## Elementos

| Elemento | Responsabilidad | ADR |
|---|---|---|
| App | Todo lo personal: cuentas, movimientos, ajustes, categorías, tasas, presupuestos, informes, exportación y sincronización del libro. Guarda el libro como eventos inmutables en el dispositivo. Es la misma en Windows, Linux y Android. | 0008, 0011 |
| Servidor social | Registro e inicio de sesión, amistades, grupos y el cálculo de las partes de cada gasto de grupo, que es el que vale. | 0002, 0005, 0010 |
| Destino de sincronización | Lo elige y lo controla el usuario. Solo recibe lotes cifrados: quien tenga acceso al destino no puede leer el libro sin la frase de paso. En Android no está la sincronización por Git. | 0003, 0012 |
| Almacén de secretos del sistema | Guarda lo que no debe quedar en archivos: el token de sesión, la frase de paso del libro y las credenciales de Git. En Android, los secretos van en las preferencias privadas de la app, cifrados con una clave del Android Keystore. | 0008 |

## Qué cruza la frontera entre la app y el servidor

- **Sube:** credenciales, búsquedas de usuarios, invitaciones y los gastos de grupo (concepto, monto, fecha, pagador y regla de división).
- **Baja:** con `GET /cambios`, las partes de los gastos de grupo que le tocan al usuario.
- **No sube nunca:** el libro, las cuentas, los saldos ni en qué cuenta aplicó cada parte (INV-16). Lo verifican `cliente/src-tauri/tests/inv16_nada_del_libro_viaja_al_servidor.rs`, en la app, y `el_esquema_no_tiene_tablas_del_libro_personal`, que falla si la base del servidor tiene tablas de cuentas, movimientos, saldos o tasas.

Las tasas de cambio las registra el usuario a mano: no hay un servicio externo de tasas.
