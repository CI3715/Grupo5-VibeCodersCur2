# ADR 0010: Dos contextos, personal y social, con una frontera de una sola vía

- **Estado:** aceptada
- **Fecha:** 2026-12-06 (documenta la frontera fijada en las entregas 5 a 7)

## Contexto

La app junta dos cosas con reglas de privacidad opuestas. Las finanzas personales (cuentas, movimientos, tasas, categorías, presupuestos) no pueden salir del dispositivo (RNF-02, INV-16). Los gastos compartidos con amigos (usuarios, amistades, grupos, gastos de grupo) necesitan un servidor para que todos vean lo mismo. Las dos se tocan en un punto: mi parte de un gasto de grupo termina siendo un gasto en una de mis cuentas.

## Decisión

### Contexto personal (el libro)

- Vive solo en el dispositivo, como eventos en SQLite (ver ADR 0011).
- Dueño: los crates `dominio` y `aplicacion` y los comandos de la app.
- Entre dispositivos del mismo usuario viaja cifrado por Git o por una carpeta compartida, nunca por el servidor (ver ADR 0012).

### Contexto social (el servidor)

- Usuarios, amistades, grupos, miembros y gastos de grupo, en Postgres (ADR 0002), detrás del servidor Axum desplegado en Render (ADR 0005).
- El servidor calcula las partes con el crate `division` y es el que vale; la app usa el mismo crate solo para la vista previa.

### La frontera

- **De la app al servidor** sube solo lo social: credenciales, búsquedas de usuarios, invitaciones y el gasto de grupo (concepto, monto, fecha, pagador y regla). Lo hacen dos adaptadores, `ClienteSocialHttp` y `ServidorSincronizacionHttp`; nada más en la app abre conexiones al servidor.
- **Del servidor a la app** baja `GET /cambios`: las partes de los gastos de grupo que le tocan al usuario.
- **La traducción ocurre del lado personal.** El usuario elige en qué cuenta se aplican las partes de cada grupo, y la app guarda un evento `GastoDeGrupoAplicado` en su libro. La cuenta elegida, el saldo y el resto del libro no suben nunca.

## Alternativas consideradas

1. **Todo en el servidor:** simplifica la sincronización, pero el servidor vería las finanzas personales de cada usuario. Choca con RNF-02 e INV-16.
2. **Todo local, compartiendo grupos por archivos:** sin servidor que ordene, dos personas pueden registrar gastos que se contradicen y no hay quien decida.
3. **Subir el gasto ya aplicado a una cuenta:** le diría al servidor qué cuentas tiene cada usuario.

## Consecuencias

- `inv16_nada_del_libro_viaja_al_servidor` revisa el código que arma las peticiones y falla si aparecen cuentas, movimientos, saldos o tasas.
- Sin sesión o sin red, el contexto personal funciona completo; el social espera (la cola de gastos de grupo, ADR 0012).
- Una parte de grupo no se puede corregir desde el libro (RF-COM-10): se corrige el gasto en el grupo y baja la nueva parte.
- El servidor no sabe cuánto dinero tiene nadie; por eso los informes de la Entrega 10 se calculan solo en la app.
