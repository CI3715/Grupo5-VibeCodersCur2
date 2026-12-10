# Deuda técnica conocida

Partidas de alcance o diseño que quedaron fuera a propósito, con la razón,
para no perderlas de vista ni redescubrirlas por sorpresa más adelante.

## Android: sin sincronización por Git y solo ARM64 (Entrega 10)

**Qué y dónde:** desde la Entrega 10 se publica un `.apk` para Android (job `android` de `.github/workflows/release.yml`). Tiene dos límites:
- La sincronización del libro por Git está desactivada en Android, en la interfaz y en el núcleo. En Windows y Linux funciona igual.
- Solo se compila para ARM64 (`aarch64-linux-android`): no hay `.apk` para teléfonos de 32 bits (`armeabi-v7a`) ni para emuladores x86.

**Por qué se aceptó:** el `.apk` se agregó al final de la Entrega 10, y se priorizó que las funciones personales y sociales funcionaran en el teléfono. La sincronización por Git en Android depende de `git2` con OpenSSL compilado para Android y de las credenciales en el Keystore, y no se probó en teléfonos. ARM64 cubre casi todos los teléfonos actuales, y cada arquitectura más alarga la compilación del release.

**Impacto si no se paga:** quien usa la app en el teléfono no puede sincronizar el libro entre el teléfono y sus otros dispositivos. Los teléfonos de 32 bits no pueden instalarla.

**Cómo resolverla:**
1. Probar en un teléfono `git2` con el OpenSSL de Android: clonar, traer y publicar por HTTPS con token (3 h).
2. Quitar la desactivación en la interfaz y en el núcleo (1 h).
3. Prueba de sincronización entre un teléfono y una computadora con el mismo destino (2 h).
4. Si hace falta, agregar `armv7-linux-androideabi` al job `android` de `release.yml` y a `about.toml` (2 h).

## Informes anuales de la Entrega 10

El banco de rendimiento de la Entrega 10
(`cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000_movimientos_informes_anuales_entrega_10`)
mide los informes reales con un libro de 50.000 movimientos:

- **Gasto por categoría anual y mensual con límites:** implementado en
  `ConsultarAvancePresupuestario::ejecutar_rango`.
- **Patrimonio con evolución mensual:** implementado en
  `ConsultarPatrimonio::ejecutar_rango`; clasifica los eventos una sola vez
  y mantiene saldos incrementales entre cierres mensuales.
- **Evolución mensual de ingresos/gastos/neto de un año:** implementado en
  `ConsultarEvolucionMensual::ejecutar`
  (`crates/aplicacion/src/casos_uso/consultar_evolucion_mensual.rs`), con
  el comando `informe_evolucion_mensual` y la pantalla
  `/informes/evolucion-mensual`. El banco lo mide junto con los otros dos
  y exige menos de 1s.

Además, ninguno de los informes de `aplicacion` (ni los tres de arriba, ni
`ConsultarAvancePresupuestario`, ni `DetalleCuenta`) usa todavía los
índices parciales de categorías/presupuestos agregados en la Entrega 9
(`idx_eventos_gastos_categoria_mes` y similares): todos leen con
`AlmacenEventos::listar()`, que no filtra en SQL. Hoy no hace falta
conectarlos (los tiempos miden muy por debajo de 1s), pero si algún
informe nuevo necesita filtrar por categoría o por rango de fechas
directamente en SQL, esos índices y los métodos indexados de
`AlmacenEventosSqlite` (`gastos_de_categoria_en_rango_de_meses`, etc.) ya
están listos para usarse.

## Solicitudes de cobro y de división sin implementar (Entrega 10)

**Qué y dónde:** RF-SOC-07 a RF-SOC-09 y el escenario ESC-07 no están implementados. Faltan, en el servidor, la tabla de solicitudes (`servidor/migrations/`), los casos de uso de crear, responder, cancelar y listar (`servidor/src/aplicacion/casos_uso/`) y las rutas `/solicitudes` (`servidor/src/routes/`). En la app faltan los métodos en `ClienteSocial` (`crates/aplicacion/src/puertos/cliente_social.rs`), la aplicación del evento en `AplicarCambios` (`crates/aplicacion/src/casos_uso/cambios_grupo.rs`) y la pantalla. El diseño está en `docs/c4/secuencia-solicitud-de-cobro.md`.

**Por qué se aceptó:** se priorizaron los grupos de gastos (Entregas 6 y 7), la sincronización del libro (Entrega 8) y el release (Entrega 10). Los grupos cubren el mismo caso, registrar lo que una persona le debe a otra, y las solicitudes reusan sus piezas ya probadas: la cola con `Idempotency-Key`, `GET /cambios`, el crate `division` y la aplicación idempotente en el libro. Lo que falta es alcance funcional, no arquitectura nueva.

**Impacto si no se paga:** un usuario no puede cobrarle a un amigo ni dividir una cuenta sin crear un grupo. Mientras tanto, puede crear un grupo de dos y registrar el gasto ahí. ESC-07 no pasa.

**Cómo resolverla:** seguir el diagrama de secuencia:
1. Migración de `solicitudes`, con estado y una restricción para que solo se responda una vez (1 h).
2. Dominio y casos de uso con sus falsos y pruebas, incluida la autorización de ESC-07 (6 h).
3. Repositorio Postgres que guarde la solicitud y sus eventos de `registro_cambios` en una transacción (3 h).
4. Rutas y contrato en `servidor/openapi.yaml` (3 h).
5. En la app: métodos de `ClienteSocial`, comandos y un evento `SolicitudAceptadaAplicada` en `AplicarCambios` (6 h).
6. Pantalla de solicitudes (4 h).
7. Prueba de punta a punta de ESC-07 (2 h).

Estimación: 25 h.

**Condición de disparo:** antes de publicar una versión que se presente como completa (`v1.0.0`), porque RF-SOC-07 a RF-SOC-09 son obligatorios (M).
