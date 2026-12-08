# Deuda técnica conocida

Partidas de alcance o diseño que quedaron fuera a propósito, con la razón,
para no perderlas de vista ni redescubrirlas por sorpresa más adelante.

## Android (.apk) fuera de alcance — decisión del profesor (Entrega 10)

La Entrega 10 solo entrega instaladores de Windows (`.msi`) y Linux
(`.deb`). El profesor decidió explícitamente que el `.apk` de Android
**no** se entrega esta vez: no se agregó soporte para Android en el
pipeline de release, en `tauri.conf.json` ni en ningún otro lado. Si en
algún momento se retoma, hay que revisar desde cero los requisitos de
firma, permisos y empaquetado de Android — nada de esto se evaluó ni se
preparó para esta entrega.

## Informes anuales que todavía no existen (Entrega 10)

El banco de rendimiento de la Entrega 10
(`cargo test -p infraestructura --release -- --ignored --nocapture banco_de_50_000_movimientos_informes_anuales_entrega_10`)
mide los informes reales que ya existen (gasto por categoría anual y
mensual con límites, de Jose) y deja documentado, con una medición
explícita, lo que falta:

- **Patrimonio con evolución de 12 meses en un solo recorrido:** no
  existe. Solo hay `ConsultarPatrimonio::ejecutar(fecha)`, de un solo
  día. Llamarla 12 veces (una por mes) como sustituto tardó ~1.4s sobre
  50.000 movimientos — ya por encima del segundo que pide la Entrega 10,
  así que la función de un solo recorrido no es una mejora cosmética,
  hace falta para cumplir el requisito de rendimiento.
- **Evolución mensual de ingresos/gastos/neto de un año:** no existe ni
  como función de `aplicacion`. Solo se midió la lectura cruda de
  eventos (sin convertir moneda ni aplicar reglas de negocio): ~94ms
  sobre 50.000 movimientos, así que la lectura no es el cuello de
  botella — lo que falta es la función en sí.

Además, ninguno de los informes de `aplicacion` (ni los dos de arriba, ni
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
