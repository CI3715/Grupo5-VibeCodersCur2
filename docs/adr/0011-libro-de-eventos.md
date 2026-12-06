# ADR 0011: El libro personal es una lista de eventos inmutables

- **Estado:** aceptada
- **Fecha:** 2026-12-06 (documenta un modelo que ya estaba en uso; el orden determinista es de la Entrega 8)

## Contexto

Un movimiento registrado no se puede editar ni borrar: una corrección deja rastro (INV-04) y el saldo es siempre la suma de los movimientos (INV-05). Además, el mismo libro tiene que poder vivir en varios dispositivos y converger sin un servidor que ordene (Entrega 8), y los informes necesitan el estado de cualquier fecha pasada, no solo el actual.

## Decisión

### Eventos

El libro guarda hechos, no estado. Los tipos son: `CuentaCreada`, `MovimientoRegistrado`, `MovimientoCorregido`, `MonedaCreada`, `TasaRegistrada`, `TasaEliminada`, `MonedaBaseCambiada`, `GastoDeGrupoAplicado`, `CategoriaCreada`, `CategoriaRenombrada`, `CategoriaArchivada`, `CategoriaEliminada`, `PresupuestoDefinido` y `PresupuestoQuitado`. Su formato está en `docs/formato-exportacion.md`.

Cada evento lleva un id único, el momento de registro, el dispositivo de origen y sus datos. Los montos van como texto decimal, nunca como número.

### Nada se modifica

- Corregir un movimiento agrega un `MovimientoCorregido` con la diferencia; el original queda igual y marcado como corregido.
- "Eliminar" una tasa o una categoría es otro evento; lo que ya pasó sigue en el historial.

### El estado se reconstruye

Saldos, monto vigente, tasa vigente, moneda base, categorías y presupuestos se calculan recorriendo los eventos (`calcular_saldo`, `proyectar_categorias`, `proyectar_presupuestos`, etc.). No hay tablas de saldos guardados.

### Orden determinista

`AlmacenEventos::listar()` devuelve los eventos ordenados por momento, luego dispositivo y luego id. El orden de inserción local no sirve porque cada dispositivo tiene el suyo. Con los mismos eventos, dos dispositivos obtienen el mismo orden y por lo tanto el mismo estado.

### Almacenamiento

Una tabla `eventos` en SQLite con `id UNIQUE`. Se escribe con `INSERT OR IGNORE`, así importar dos veces el mismo evento no lo duplica (INV-13). Un evento con un id conocido y otro contenido se rechaza.

## Alternativas consideradas

1. **Tablas de estado (cuentas con columna saldo):** más simple de leer, pero una corrección pisaría el valor anterior y fusionar dos dispositivos obligaría a resolver conflictos campo por campo.
2. **Estado más registro de auditoría aparte:** dos fuentes de verdad que pueden diferir.
3. **Instantáneas periódicas del estado:** aceleran la lectura, pero hoy no hace falta (ver consecuencias) y agregan otro formato que versionar.

## Consecuencias

- La fusión entre dispositivos es una unión de conjuntos sin conflictos (ADR 0012).
- Exportar el libro es exportar sus eventos; importar es fusionarlos.
- Calcular el estado de una fecha pasada es recorrer los eventos hasta esa fecha.
- El costo es leer todos los eventos en cada consulta. Con 50.000 movimientos el gasto por categoría tarda menos de 220 ms y la lectura cruda unos 94 ms (banco de Seijas en `sqlite_eventos.rs`). Si hiciera falta, los índices parciales de la Entrega 9 ya permiten filtrar en SQL.
- Un evento mal formado no se puede arreglar editándolo; hay que agregar otro que lo compense.
