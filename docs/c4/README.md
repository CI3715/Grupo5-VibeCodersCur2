# Diagramas C4 — Cuentas Claras

Arquitectura de Cuentas Claras con el modelo C4: de lo general (quién usa el sistema y con qué se conecta) a lo particular (qué piezas hay dentro de cada parte). Las decisiones detrás de cada diagrama están en las ADR de `docs/adr/`.

| Diagrama | Qué muestra |
|---|---|
| [Nivel 1 — Contexto](1-contexto.md) | Las personas, las dos piezas desplegables (la app, para escritorio y Android, y el servidor) y los sistemas externos. |
| [Nivel 2 — Contenedores](2-contenedores.md) | Qué corre dentro de cada pieza: interfaz, núcleo, base local, API y base del servidor. |
| [Nivel 3 — Componentes](3-componentes.md) | Las piezas del núcleo de la app y de la API del servidor: casos de uso, puertos y adaptadores. |
| [Despliegue](despliegue.md) | Dónde corre cada contenedor en producción: la computadora o el teléfono del usuario, Render, Neon y GitHub. |

## Diagramas de secuencia

| Secuencia | Qué muestra |
|---|---|
| [Gasto de grupo hasta los balances](secuencia-gasto-de-grupo.md) | La cola con `Idempotency-Key`, el cálculo en el servidor, la parte que llega a cada libro con `GET /cambios` y los balances. |
| [Sincronización del libro](secuencia-sincronizacion-del-libro.md) | Lotes cifrados entre los dispositivos del mismo usuario, por Git o por carpeta, sin pasar por el servidor. |
| [Solicitud de cobro aceptada](secuencia-solicitud-de-cobro.md) | **Diseño propuesto, no implementado:** cómo llegaría la deuda a los libros de ambos usuarios. |

## Cómo leerlos

Los diagramas están escritos en [Mermaid](https://mermaid.js.org/) dentro de cada archivo. GitHub los dibuja directamente; en VS Code, la vista previa de Markdown necesita la extensión *Markdown Preview Mermaid Support*.

Cada caja dice su nombre, su tipo y tecnología entre corchetes, y qué hace. Cada flecha dice qué viaja y, entre corchetes, por dónde. Los colores siguen la convención de C4:

| Color | Elemento |
|---|---|
| Azul oscuro | Persona |
| Azul | Pieza o contenedor de Cuentas Claras |
| Azul claro | Componente (nivel 3) |
| Gris | Sistema externo, fuera de nuestro control |
| Recuadro punteado | Límite: lo que está adentro forma parte de la misma pieza |
