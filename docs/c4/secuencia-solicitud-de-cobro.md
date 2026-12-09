# Secuencia — Solicitud de cobro aceptada hasta los libros de ambos

> **Diseño propuesto, no implementado.** Las solicitudes de cobro y de división (RF-SOC-07 a RF-SOC-09, ESC-07) no existen todavía: ni las rutas `/solicitudes` en el servidor, ni su tabla, ni la pantalla en la app. Este diagrama muestra cómo encajarían con lo que ya existe, para que implementarlas sea seguirlo. La partida está en [`docs/deuda-tecnica.md`](../deuda-tecnica.md).

El diseño reusa las mismas piezas que el [gasto de grupo](secuencia-gasto-de-grupo.md): el servidor guarda la solicitud y deja un evento por usuario en `registro_cambios`, y cada app lo trae con `GET /cambios` y lo aplica una sola vez en su libro. Las rutas son las de la tabla de la API de la especificación.

Ana le prestó a Beto 30.00 para un taxi y le envía una solicitud de cobro. Carla no es parte de la solicitud.

```mermaid
sequenceDiagram
    autonumber
    actor Ana as Ana (emisora)
    participant NA as Núcleo de Ana
    participant API as API del servidor
    participant PG as Base del servidor
    participant NB as Núcleo de Beto
    actor Beto as Beto (destinatario)
    actor Carla as Carla (tercera)

    Note over Ana,Carla: Diseño propuesto, no implementado
    Ana->>NA: Cobrarle a Beto 30.00 por el taxi, con fecha
    NA->>API: POST /solicitudes, tipo cobro, destinatario, monto, moneda, concepto y fecha
    API->>PG: ¿Ana y Beto tienen una amistad aceptada?
    API->>PG: Una transacción: solicitud pendiente y SolicitudRecibida para Beto en registro_cambios
    API-->>NA: 201 con la solicitud pendiente

    NB->>API: GET /cambios?desde=cursor
    API-->>NB: SolicitudRecibida
    NB-->>Beto: Muestra la solicitud pendiente, sin tocar el libro

    Carla->>API: POST /solicitudes/:id/respuesta, desde su app
    API-->>Carla: 404, el mismo código que si no existiera

    Beto->>NB: Acepta
    NB->>API: POST /solicitudes/:id/respuesta, aceptar
    API->>PG: ¿Beto es el destinatario y la solicitud sigue pendiente?
    API->>PG: Una transacción: solicitud aceptada, la deuda de Beto con Ana y un SolicitudAceptada con id único para cada uno
    API-->>NB: 200

    par Libro de Ana
        NA->>API: GET /cambios
        API-->>NA: SolicitudAceptada, le deben 30.00
        NA->>NA: Un ingreso de 30.00 en la cuenta que elija Ana
    and Libro de Beto
        NB->>API: GET /cambios
        API-->>NB: SolicitudAceptada, debe 30.00
        NB->>NB: Un gasto de 30.00 en la cuenta que elija Beto
    end
    Note over NA,NB: Cada evento se aplica una sola vez por su id: sincronizar de nuevo no duplica el movimiento
```

## Reglas que el diseño cubre

| Regla | Dónde se aplicaría |
|---|---|
| Solo entre amigos con la amistad aceptada; tras eliminar la amistad no se pueden crear solicitudes nuevas (RF-SOC-06, RF-SOC-07) | Caso de uso `CrearSolicitud`, contra `RepositorioAmistades` |
| Solo el destinatario responde, y una solicitud respondida no se puede volver a responder (RF-SOC-09) | Caso de uso `ResponderSolicitud`, con la comprobación del estado dentro de la transacción |
| El emisor puede cancelarla mientras esté pendiente (RF-SOC-07) | `DELETE /solicitudes/:id`, caso de uso `CancelarSolicitud` |
| Un tercero no la ve ni la responde, y no sabe si existe (ESC-07, reglas de la API) | La misma respuesta 404 que para una solicitud inexistente |
| Aceptar genera una deuda, nunca una deuda y un gasto compartido a la vez (RF-SOC-09) | Una sola transacción en el servidor |
| La deuda aparece en el balance consolidado de ambos (ESC-07, RF-COM-11) | La deuda queda guardada en el servidor junto a los balances de grupo |
| Un único movimiento en cada libro (ESC-07, INV-13) | `AplicarCambios`, con un evento nuevo del tipo `SolicitudAceptadaAplicada` identificado por el id del evento remoto, igual que `GastoDeGrupoAplicado` |
| Rechazar cierra la solicitud sin efecto contable (RF-SOC-09) | El servidor no crea `SolicitudAceptada`; los libros no cambian |

**Decisión pendiente para el equipo:** qué movimiento genera cada lado. La propuesta es un ingreso para quien cobra y un gasto para quien debe, en la cuenta que cada uno elija. Así queda igual que en los gastos de grupo, donde cada libro registra solo lo que le toca a su dueño.
