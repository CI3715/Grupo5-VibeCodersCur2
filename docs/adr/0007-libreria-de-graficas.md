# ADR 0007: Librería de gráficas para los informes financieros (Recharts)

- **Estado:** aceptada
- **Fecha:** 2026-12-06 (documenta una decisión tomada para la Entrega 10)

## Contexto

La Entrega 10 incorpora tres informes financieros en la interfaz (`cliente/src/app/informes/patrimonio`, `/informes/gasto-categoria` y `/informes/evolucion-mensual`):

1. **Patrimonio:** evolución mensual de patrimonio neto (línea) y composición al cierre por cuenta y por moneda (barras).
2. **Gasto por categoría:** barras por categoría y desglose por subcategoría, con línea de referencia cuando existe un límite de presupuesto.
3. **Evolución mensual:** barras agrupadas de ingresos y gastos combinadas con una línea de resultado neto por mes.

La librería elegida tiene que cumplir las restricciones del stack de la app (ver ADR 0008 y ADR 0009):

- Funcionar en Next.js 16 con React 19 y compilación estática (`output: "export"`), sin depender de servicios externos ni telemetría.
- Adaptarse desde pantallas estrechas (`360 px` de ancho mínimo de ventana) hasta escritorio sin desbordar el contenedor.
- Renderizar los valores entregados por el núcleo en Rust sin obligar a calcular ni transformar reglas de negocio en TypeScript (`Number` o `parseFloat`), y tolerar meses o categorías sin datos cuando falta una tasa de cambio (`faltante`).

## Decisión

- **Librería:** `recharts` en `cliente/package.json`.
- **Contenedor responsivo:** todas las gráficas se envuelven en `<ResponsiveContainer width="100%" height="100%">` dentro de un bloque con altura fija, para que recalculen su ancho automáticamente desde `360 px`.
- **Tipos de gráfica usados:**
  - `LineChart` y `BarChart` en `/informes/patrimonio`.
  - `BarChart` con `ReferenceLine` (para el límite de presupuesto) en `/informes/gasto-categoria`.
  - `ComposedChart` combinando `Bar` (ingresos y gastos) y `Line` con `connectNulls={false}` (resultado neto, dejando huecos visibles cuando un mes tiene `faltante`) en `/informes/evolucion-mensual`.
- **Frontera con el núcleo:** el servicio `informesService.ts` recibe los montos como texto desde los comandos Tauri (`informe_patrimonio`, `informe_gasto_categoria`, `informe_evolucion_mensual`) y la interfaz los pasa directamente a los componentes de Recharts sin hacer aritmética en el cliente.

## Alternativas consideradas

1. **Chart.js (`react-chartjs-2`):** dibuja sobre `<canvas>`, obliga a registrar escalas y controladores de forma imperativa y complica la composición declarativa dentro de componentes de React 19.
2. **Apache ECharts (`echarts-for-react`):** ofrece muchas visualizaciones, pero añade un peso considerable al bundle estático y requiere gestionar instancias del DOM y redimensionamientos manuales.
3. **SVG escrito a mano sin librería:** evitaría una dependencia externa, pero trasladaría al frontend el cálculo de escalas, ejes, márgenes y cortes por valores nulos, aumentando el riesgo de errores visuales en pantallas de `360 px`.

## Consecuencias

- Las tres pantallas de informes comparten componentes declarativos (`XAxis`, `YAxis`, `CartesianGrid`, `ResponsiveContainer`) estilizados con la misma paleta de Tailwind.
- El bundle de `cliente/out/` crece ligeramente por incluir `recharts` y sus utilidades internas de `d3`, pero sigue compilando como estático sin llamadas de red.
- Recharts renderiza SVG en el DOM; para el volumen esperado de los informes (meses en un rango o categorías del libro) el rendimiento es inmediato, aunque no está pensado para series de decenas de miles de puntos sin agrupar.
