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
