# Secuencia — Sincronización del libro entre dispositivos

El usuario tiene la app en una laptop y en otro equipo, y configuró el mismo destino en los dos: un repositorio Git o una carpeta compartida. El servidor no participa (ADR 0010, ADR 0012). Lo que viaja son lotes de eventos cifrados con la frase de paso del usuario (ADR 0003).

```mermaid
sequenceDiagram
    autonumber
    actor Usuario
    participant UI as Interfaz (laptop)
    participant N as Núcleo (laptop)
    participant S as Almacén de secretos
    participant BL as Base local (laptop)
    participant D as Destino (repositorio Git)
    participant N2 as Núcleo (otro equipo)

    Usuario->>UI: Sincronizar ahora
    Note over UI,N: También corre sola al abrir la app si hay un destino configurado
    UI->>N: invoke sincronizar_libro
    N->>S: Lee la frase de paso y las credenciales de Git
    N->>N: SincronizarLibro.ejecutar

    loop Hasta 3 intentos, si otro dispositivo publicó mientras tanto
        N->>D: traer, con git fetch y fusión
        D-->>N: Lotes de otros dispositivos que este todavía no leyó
        loop Cada lote recibido
            N->>N: Descifra todo el lote con la frase y valida todo el JSONL
            N->>BL: Inserta los eventos nuevos y marca el lote como leído
        end
        opt Hay eventos de este dispositivo sin enviar (el lote se arma una sola vez)
            N->>BL: Eventos propios que todavía no se enviaron
            N->>N: Los escribe en JSONL y los cifra con la frase
            N->>D: enviar, escribe el archivo del lote en dispositivos/laptop/
            N->>BL: Marca esos eventos como enviados
        end
        N->>D: publicar, con commit y push
        alt Push aceptado
            D-->>N: OK, termina el ciclo
        else El remoto cambió
            D-->>N: RemotoCambio, se vuelve a traer y a publicar el mismo lote
        end
    end

    N->>BL: Guarda el momento de la sincronización
    N-->>UI: Eventos enviados, recibidos y rechazados

    Note over N2,D: El otro equipo hace lo mismo al abrir o a pedido
    N2->>D: traer
    D-->>N2: El lote de la laptop
    N2->>N2: Lo descifra con la misma frase e inserta los eventos
```

Con una **carpeta compartida** el flujo es el mismo, salvo dos pasos: *traer* lee los archivos de la carpeta y *publicar* no hace nada, porque el archivo ya quedó escrito al *enviar*. Syncthing, Dropbox o el medio que el usuario use se encarga de copiarlo al otro equipo.

## Qué garantiza

| Garantía | Cómo | Dónde se prueba |
|---|---|---|
| Los dos equipos terminan con el mismo libro | Los eventos son inmutables y tienen id único. Se insertan con `INSERT OR IGNORE` y se ordenan siempre igual (ADR 0011). | `dos_dispositivos_convergen_por_git`, `dos_dispositivos_convergen_por_carpeta` |
| Repetir la sincronización no cambia nada | Un lote se marca como leído solo después de fusionarlo, y un evento como enviado solo después de escribir su lote. | `dos_dispositivos_fusionan_eventos_y_repetir_es_idempotente` |
| Git no tiene conflictos | Cada dispositivo escribe solo en `dispositivos/<su id>/` y nunca reescribe un lote. Si otro publicó primero, se trae y se reintenta el push con el mismo lote. | `enviar_dos_veces_el_mismo_lote_no_hace_nada` |
| Un lote dañado o con otra frase no toca el libro | Primero se autentica y descifra todo el lote, después se valida todo el formato, y solo entonces se modifica el libro. | `crates/aplicacion/src/casos_uso/sincronizar_libro.rs` |
| Un evento con el mismo id y otro contenido no pisa el local | Se rechaza y se informa en el resultado, sin detener la sincronización. | `crates/aplicacion/src/casos_uso/sincronizar_libro.rs` |
| Ni la frase ni las credenciales salen del equipo | Viven en el almacén de secretos. No van en el lote, en la base ni en el destino. | `cliente/src-tauri/src/adaptadores/secretos_sincronizacion.rs` |
