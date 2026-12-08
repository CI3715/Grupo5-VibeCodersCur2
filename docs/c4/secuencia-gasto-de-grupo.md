# Secuencia — Gasto de grupo hasta los balances

Ana y Beto están en el mismo grupo. Ana registra una cena de 30.00 que pagó ella, dividida en partes iguales. La secuencia tiene tres tramos:

1. El gasto llega al servidor, aunque Ana esté sin conexión al registrarlo.
2. La parte de cada uno llega a su libro personal.
3. Cualquiera de los dos ve los balances del grupo.

```mermaid
sequenceDiagram
    autonumber
    actor Ana
    participant UIA as Interfaz de Ana
    participant NA as Núcleo de Ana
    participant BLA as Base local de Ana
    participant API as API del servidor
    participant PG as Base del servidor
    participant NB as Núcleo de Beto
    actor Beto

    Note over Ana,PG: 1. Registrar el gasto
    Ana->>UIA: Cena, 30.00, pagó Ana, partes iguales con Beto
    UIA->>NA: invoke previsualizar_division
    NA-->>UIA: 15.00 y 15.00, calculadas con el crate division
    Ana->>UIA: Confirma
    UIA->>NA: invoke registrar_gasto_grupo
    NA->>NA: Genera la Idempotency-Key
    NA->>BLA: Guarda el gasto y su clave en cola_gastos
    NA->>API: POST /grupos/:id/gastos con el token y la clave
    alt Hay conexión
        API->>API: Valida el token (UsuarioAutenticado)
        API->>PG: ¿Ana, el pagador y los participantes son miembros aceptados?
        API->>API: Recalcula las partes con division::dividir
        API->>PG: Una transacción: gasto, partes, la clave y un ParteDeGastoDeGrupo por participante en registro_cambios
        API-->>NA: 201 con el gasto guardado
        NA->>BLA: Saca el gasto de la cola
        NA-->>UIA: Gasto registrado
    else Sin conexión o servidor caído
        NA-->>UIA: Queda en la cola, pendiente de envío
        Note over NA,API: Se reenvía al volver la conexión, con la misma clave. Si el servidor ya lo tenía, responde 200 con el mismo gasto y no lo duplica.
    end

    Note over Ana,Beto: 2. Cada parte llega al libro de su dueño
    NA->>API: GET /cambios?desde=cursor
    API->>PG: Eventos de Ana posteriores al cursor
    API-->>NA: Su ParteDeGastoDeGrupo de 15.00, el nuevo cursor y hay_mas
    NA->>NA: AplicarCambios
    alt Ana ya eligió en qué cuenta se aplica este grupo
        NA->>BLA: Una transacción: evento GastoDeGrupoAplicado (gasto de 15.00) y el nuevo cursor
    else Todavía no eligió cuenta
        NA->>BLA: La parte queda en pendientes_de_aplicar y el cursor avanza
    end
    NB->>API: GET /cambios?desde=cursor, en su próxima sincronización
    API-->>NB: Su ParteDeGastoDeGrupo de 15.00
    NB->>NB: AplicarCambios en el libro de Beto, igual que en el de Ana

    Note over Ana,Beto: 3. Ver los balances del grupo
    Beto->>NB: Abre el grupo
    NB->>API: GET /grupos/:id
    API->>PG: ¿Beto es miembro? Gastos y partes del grupo
    API->>API: division::calcular_balances, lo que pagó cada uno menos lo que le toca
    API-->>NB: Ana +15.00, Beto −15.00
    NB-->>Beto: Muestra los balances
```

## Qué garantiza

| Garantía | Cómo | Dónde se prueba |
|---|---|---|
| Un reintento no duplica el gasto | La clave se guarda en la cola **antes** de enviar. El servidor guarda la clave en la misma transacción que el gasto: con la misma clave y los mismos datos devuelve el gasto ya creado, y con otros datos responde 409. | `la_misma_clave_con_la_misma_huella_devuelve_el_gasto_ya_creado`, `la_misma_clave_con_otra_huella_devuelve_el_conflicto` |
| Las partes suman exactamente el monto (ESC-10) | El servidor recalcula con `division::dividir` y no confía en las partes que manda la app. Los céntimos que sobran se reparten de forma determinista. | `crates/division` |
| Los balances suman cero (INV-08) | `calcular_balances`: lo pagado menos la parte de cada miembro. | `crates/division/tests/inv08_balances_suman_cero.rs` |
| Un movimiento por parte en cada libro (INV-13, INV-15) | Cada evento de `/cambios` trae su id, y el libro guarda un evento por id. El lote y el cursor se guardan juntos. | `reaplicar_el_mismo_lote_y_reiniciar_cursor_no_duplica` |
| Solo los miembros ven el grupo (ESC-08) | Los casos de uso verifican la membresía antes de leer o escribir. | `servidor/src/aplicacion/casos_uso/autorizacion_grupo.rs` |
| El libro no sube | Al servidor solo van los datos del gasto. La cuenta en que cada uno aplica su parte se elige y se guarda en la app. | `cliente/src-tauri/tests/inv16_nada_del_libro_viaja_al_servidor.rs` |

La sincronización con el servidor se dispara al registrar el gasto, al abrir la app con sesión, cada 5 minutos y al volver la conexión. Un 401 detiene todo y pide iniciar sesión otra vez (ADR 0012).
