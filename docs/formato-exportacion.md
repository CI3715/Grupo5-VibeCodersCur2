# Formato de exportación del libro

La exportación es UTF-8 en formato JSON Lines (JSONL): un objeto JSON por
línea. El texto descrito aquí es el contenido del libro antes de cifrarlo.
Una exportación cifrada envuelve estos bytes con la cabecera del formato de
cifrado documentado en la [ADR 0003](./adr/0003-cifrado-de-exportaciones.md).

## Encabezado

La primera línea identifica el formato y describe la exportación:

```json
{"formato":"cuentas-claras-libro","version":1,"exportado_en":"2026-11-26T19:00:00Z","eventos":1}
```

| Campo | Tipo | Descripción |
|---|---|---|
| `formato` | texto | Identificador estable `cuentas-claras-libro`. |
| `version` | entero | Versión del formato JSONL. La versión actual es `1`. |
| `exportado_en` | texto | Momento de exportación en RFC 3339. |
| `eventos` | entero no negativo | Cantidad exacta de registros de evento que siguen al encabezado. |

## Registros

Cada línea posterior es un evento inmutable:

```json
{"id":"evento-1","tipo":"CuentaCreada","registrado_en":"2026-11-20T09:00:00Z","dispositivo":"laptop","datos":{"cuenta_id":"cuenta-1","nombre":"Efectivo","tipo":"efectivo","moneda":"USD","saldo_inicial":"100.00"}}
```

| Campo | Tipo | Descripción |
|---|---|---|
| `id` | texto no vacío | Identificador único del evento. La fusión usa este campo como clave. |
| `tipo` | texto | Uno de los tipos documentados abajo. |
| `registrado_en` | texto | Momento de registro en RFC 3339. |
| `dispositivo` | texto no vacío | Identificador del dispositivo que originó el evento. |
| `datos` | objeto | Campos específicos del tipo de evento. Los montos se representan como texto decimal, nunca como números JSON. |

Los eventos se exportan en orden determinista: `registrado_en`, `dispositivo`
y `id`, en orden ascendente. Los registros no contienen credenciales, tokens
de sesión, la frase de paso, el cursor del servidor, elecciones locales de
cuenta por grupo ni colas de sincronización.

## Tipos de evento

### `CuentaCreada`

Registra la identidad, tipo, moneda y saldo inicial de una cuenta.

| Campo de `datos` | Tipo | Descripción |
|---|---|---|
| `cuenta_id` | texto | Identificador de la cuenta. |
| `nombre` | texto | Nombre visible de la cuenta. |
| `tipo` | texto | Tipo de cuenta del catálogo de la aplicación, por ejemplo `efectivo` o `banco`. |
| `moneda` | texto | Código de moneda. |
| `saldo_inicial` | texto decimal | Saldo inicial de la cuenta. |

### `CategoriaCreada`

Registra una categoría personal:

| Campo | Tipo | Descripción |
|---|---|---|
| `categoria_id` | texto | Identificador de la categoría. |
| `nombre` | texto | Nombre visible. |
| `tipo` | texto | `ingreso` o `gasto`. |
| `padre_id` | texto, opcional | Categoría principal si es una subcategoría (Entrega 9). Si falta o es `null`, es de primer nivel; así los respaldos de la Entrega 8 se siguen importando. |

### `MovimientoRegistrado`

Registra un ingreso o gasto inmutable:

| Campo | Tipo | Descripción |
|---|---|---|
| `movimiento_id` | texto | Identificador del movimiento. |
| `cuenta_id` | texto | Cuenta afectada. |
| `tipo` | texto | `ingreso` o `gasto`. |
| `monto` | texto decimal positivo | Monto en la moneda de la cuenta. |
| `fecha` | texto `AAAA-MM-DD` | Fecha contable del movimiento. |
| `categoria_id` | texto | Categoría asociada. |
| `nota` | texto o `null`, opcional | Nota del usuario; puede omitirse en eventos antiguos. |

### `MovimientoCorregido`

Agrega un ajuste; no reemplaza ni modifica el movimiento original:

| Campo | Tipo | Descripción |
|---|---|---|
| `ajuste_id` | texto | Identificador del ajuste. |
| `cuenta_id` | texto | Cuenta afectada. |
| `movimiento_id` | texto | Identificador del movimiento original. |
| `monto_correcto` | texto decimal | Monto que debió tener el original. |
| `diferencia` | texto decimal con signo | Efecto del ajuste sobre el saldo. |
| `fecha` | texto `AAAA-MM-DD` | Fecha del movimiento original. |

### `TasaRegistrada`

Registra una tasa de cambio:

| Campo | Tipo | Descripción |
|---|---|---|
| `tasa_id` | texto | Identificador de la tasa. |
| `origen` | texto | Código de moneda de origen. |
| `destino` | texto | Código de moneda de destino. |
| `valor` | texto decimal positivo de hasta 8 decimales | Unidades de destino por unidad de origen. |
| `fecha` | texto `AAAA-MM-DD` | Fecha de vigencia. |
| `fuente` | texto | Fuente de la tasa. |

### `TasaEliminada`

Marca una tasa como eliminada sin borrar su registro histórico:

| Campo | Tipo | Descripción |
|---|---|---|
| `tasa_id` | texto | Identificador de la tasa afectada. |

### `MonedaBaseCambiada`

Registra la moneda usada para presentar el patrimonio consolidado:

| Campo | Tipo | Descripción |
|---|---|---|
| `codigo` | texto | Código de la moneda base. |

### `MonedaCreada`

Registra una moneda personalizada:

| Campo | Tipo | Descripción |
|---|---|---|
| `codigo` | texto | Código único de 3 a 5 letras ASCII mayúsculas. |
| `nombre` | texto | Nombre de la moneda. |
| `simbolo` | texto | Símbolo visible. |
| `decimales` | entero de 0 a 8 | Cantidad de decimales mostrados. |

### `GastoDeGrupoAplicado`

Representa en el libro personal la parte de un gasto compartido que le
corresponde al usuario. Su `id` de evento se deriva de forma estable del id
del cambio de origen, para que distintos dispositivos creen el mismo evento.

| Campo | Tipo | Descripción |
|---|---|---|
| `origen_id` | texto | Id del cambio del que se derivó esta parte. |
| `cuenta_id` | texto | Cuenta personal a la que se aplica. |
| `grupo_id` | texto | Grupo donde se registró el gasto. |
| `grupo_nombre` | texto | Nombre del grupo. |
| `gasto_id` | texto | Id del gasto compartido. |
| `concepto` | texto | Concepto del gasto. |
| `monto` | texto decimal positivo | Parte asignada al usuario. |
| `fecha` | texto `AAAA-MM-DD` | Fecha del gasto. |
| `con_residuo` | booleano | Indica si la división dejó un residuo distribuido. |

### `CategoriaRenombrada` (Entrega 9)

Cambia el nombre visible de una categoría. No afecta ningún saldo.

| Campo | Tipo | Descripción |
|---|---|---|
| `categoria_id` | texto | Identificador de la categoría. |
| `nombre` | texto | Nuevo nombre visible. |

### `CategoriaArchivada` (Entrega 9)

Oculta una categoría de las opciones para movimientos nuevos sin borrar su
historial. No afecta ningún saldo.

| Campo | Tipo | Descripción |
|---|---|---|
| `categoria_id` | texto | Identificador de la categoría archivada. |

### `CategoriaEliminada` (Entrega 9)

Marca una categoría como eliminada sin borrar su registro histórico ni los
movimientos que ya la usaron. No afecta ningún saldo.

| Campo | Tipo | Descripción |
|---|---|---|
| `categoria_id` | texto | Identificador de la categoría eliminada. |

### `PresupuestoDefinido` (Entrega 9)

Define (o reemplaza) el límite mensual de gasto de una categoría. No afecta
ningún saldo: solo alimenta el avance del mes.

| Campo | Tipo | Descripción |
|---|---|---|
| `categoria_id` | texto | Categoría a la que aplica el límite. |
| `limite` | texto decimal positivo | Límite de gasto mensual. |
| `moneda` | texto | Código de moneda del límite. |
| `umbral` | texto decimal entre 0 y 1 | Proporción del límite a partir de la cual avisar. |
| `desde_mes` | texto `AAAA-MM` | Mes a partir del cual rige este límite. |

### `PresupuestoQuitado` (Entrega 9)

Quita el límite de gasto vigente de una categoría. No afecta ningún saldo.

| Campo | Tipo | Descripción |
|---|---|---|
| `categoria_id` | texto | Categoría a la que se le quita el límite. |
| `desde_mes` | texto, opcional | Mes `AAAA-MM` desde el que ya no rige el límite; los meses anteriores conservan el suyo. |

## Validación e importación

La aplicación valida el encabezado, la versión, el conteo, todos los
registros y los metadatos de cada evento antes de modificar el libro. Un
archivo mal formado se rechaza completo. Un registro no puede aparecer dos
veces en el mismo archivo.

Un `tipo` de evento que la versión que importa todavía no conoce (por
ejemplo, una exportación más nueva con un tipo de evento que esta versión
de la app no implementa todavía) **no rechaza el archivo**: ese evento se
guarda igual, tal como llegó, y simplemente no afecta nada hasta que una
versión que lo entienda lo interprete. Lo que sí se valida siempre son los
campos genéricos de cada registro (`id`, `tipo`, `registrado_en`,
`dispositivo`, `datos`) y que `datos` sea un objeto JSON válido.

Una vez validado el archivo, la fusión se hace en una única transacción y por
`id` de evento:

- Un id nuevo se agrega.
- Un id ya presente con el mismo tipo, momento, dispositivo y contenido se
  cuenta como existente. Para comparar objetos JSON no importa el orden de
  sus claves.
- Un id ya presente con contenido distinto se informa como rechazado; los
  demás eventos válidos del archivo se aplican.
- Los eventos locales ausentes del archivo nunca se eliminan ni modifican.

Importar el mismo archivo más de una vez es idempotente.
