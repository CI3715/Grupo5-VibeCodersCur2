# Diagramas C4 — Cuentas Claras

Arquitectura de Cuentas Claras con el modelo C4: de lo general (quién usa el sistema y con qué se conecta) a lo particular (qué piezas hay dentro de cada parte). Las decisiones detrás de cada diagrama están en las ADR de `docs/adr/`.

| Diagrama | Qué muestra |
|---|---|
| [Nivel 1 — Contexto](1-contexto.md) | Las personas, las dos piezas desplegables (app de escritorio y servidor) y los sistemas externos. |
| [Nivel 2 — Contenedores](2-contenedores.md) | Qué corre dentro de cada pieza: interfaz, núcleo, base local, API y base del servidor. |
| [Despliegue](despliegue.md) | Dónde corre cada contenedor en producción: el equipo del usuario, Render, Neon y GitHub. |

## Cómo leerlos

Los diagramas están escritos en [Mermaid](https://mermaid.js.org/) dentro de cada archivo: GitHub y la vista previa de Markdown de VS Code los dibujan sin instalar nada.

Cada caja dice su nombre, su tipo y tecnología entre corchetes, y qué hace. Cada flecha dice qué viaja y, entre corchetes, por dónde. Los colores siguen la convención de C4:

| Color | Elemento |
|---|---|
| Azul oscuro | Persona |
| Azul | Pieza o contenedor de Cuentas Claras |
| Azul claro | Componente (nivel 3) |
| Gris | Sistema externo, fuera de nuestro control |
| Recuadro punteado | Límite: lo que está adentro forma parte de la misma pieza |
