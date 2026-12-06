# ADR 0012: Dos sincronizaciones separadas, el libro entre mis dispositivos y los gastos de grupo con el servidor

- **Estado:** aceptada
- **Fecha:** 2026-12-06 (documenta las decisiones de las entregas 7 y 8)

## Contexto

Hay dos cosas que mover y no se pueden mezclar (ADR 0010). El libro personal tiene que llegar a los otros dispositivos del mismo usuario sin pasar por el servidor. Los gastos de grupo tienen que llegar al servidor aunque se registren sin conexión, y las partes de los demás tienen que bajar a la app. En los dos casos la red puede fallar a mitad de camino y reintentar no puede duplicar nada.

## Decisión

### El libro entre dispositivos propios (Entrega 8)

- Lo que viaja son **lotes de eventos cifrados** (ADR 0003), nunca la base SQLite ni el token de sesión, el cursor, la cola o las credenciales.
- Dos transportes detrás del mismo puerto `TransporteSincronizacion`: una **carpeta compartida** (Syncthing, Dropbox, una USB) o un **repositorio Git** del usuario (`git2`, con credenciales del almacén de secretos y reintento si otro publicó primero).
- Cada dispositivo escribe solo en `dispositivos/<su-id>/` y nunca reescribe un lote. Dos dispositivos nunca tocan el mismo archivo, así que Git no puede tener conflictos.
- Al traer, se importan los lotes no leídos. Como los eventos son inmutables y se guardan con `INSERT OR IGNORE`, leer un lote dos veces no cambia nada; con el orden determinista del ADR 0011, todos los dispositivos terminan en el mismo estado.
- Se sincroniza al abrir la app si hay un destino configurado, y a pedido desde la pantalla de sincronización.

### Los gastos de grupo con el servidor (Entrega 7)

- **Subida con cola:** registrar un gasto de grupo lo guarda en `cola_gastos` con una `Idempotency-Key`. La cola se envía en orden con `POST /grupos/{id}/gastos`. El servidor responde 201 o, si ya conocía la clave, 200 con lo mismo; un 409 marca el gasto como rechazado.
- **Bajada con cursor:** `GET /cambios?desde=<cursor>` devuelve eventos, el nuevo cursor y `hay_mas`. Se pide en bucle y cada lote se aplica junto con el cursor en una sola transacción.
- Orden de cada ronda: primero la cola y después los cambios, así el gasto propio vuelve en la misma ronda.
- Se dispara al abrir con sesión, cada 5 minutos y al volver la conexión. Un 401 detiene todo y pide iniciar sesión otra vez; sin red se detiene sin perder nada (la cola sigue, el cursor no avanzó).

## Alternativas consideradas

1. **Sincronizar el libro a través del servidor:** un solo mecanismo, pero el servidor guardaría el libro, aunque fuera cifrado, y dejaría de funcionar sin cuenta. Choca con RNF-02 e INV-16.
2. **Copiar el archivo SQLite entero:** dos dispositivos que escriben a la vez se pisan y el último gana.
3. **Un solo archivo de lotes compartido por todos los dispositivos:** produce conflictos de Git en cada escritura simultánea.
4. **Enviar el gasto de grupo directo, sin cola:** sin red, el gasto se pierde o el usuario tiene que repetirlo, y un reintento después de un timeout lo duplicaría.

## Consecuencias

- `convergencia-dispositivos` en `aplicacion` y las pruebas de `libro_dos_dispositivos.rs` en la app verifican que dos dispositivos convergen por Git y por carpeta.
- El destino del libro crece con el tiempo porque los lotes no se borran. Compactarlo queda para después.
- El servidor necesita guardar las claves de idempotencia y un cursor creciente por usuario (`registro_cambios`).
- Las dos sincronizaciones fallan por separado: sin servidor, el libro igual se sincroniza por Git o carpeta, y al revés.
