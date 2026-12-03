# ADR 0004: Sugerencia de categoría local con un índice en memoria

- **Estado:** propuesta (falta que aplicación confirme el tipo de entrada)
- **Fecha:** 2026-12-02

## Contexto

La Entrega 9 pide que, mientras el usuario escribe la nota de un gasto, la aplicación le proponga una categoría (RF-INF-06). La especificación (sección 2.4) fija el orden de los pasos:

1. coincidencia exacta del texto normalizado con gastos anteriores;
2. palabras significativas en común con gastos anteriores;
3. un diccionario de palabras clave de fábrica;
4. si nada coincide, ninguna sugerencia (no se adivina "Otros gastos").

También pide que los empates se resuelvan a favor de la categoría usada más recientemente, que la sugerencia muestre su motivo, que nunca proponga categorías archivadas, que solo aplique al registrar un gasto a mano y que con 50.000 movimientos aparezca en menos de 200 ms.

Todo ocurre en el dispositivo: el texto de las compras no puede salir hacia el servidor ni hacia ningún servicio externo (RNF-02, RNF-03, INV-16).

La especificación no cierra algunos puntos. El equipo los decidió el primer día de la entrega y esta ADR los deja escritos (marcados como **decisión del equipo**), junto con los que se tomaron al diseñar el crate.

## Decisión

### Dónde vive

En `crates/sugerencia`, un crate sin ninguna dependencia, ni siquiera de `dominio`. Es una función pura: no conoce el libro, los eventos, la base de datos ni Tauri. Quien la usa (el comando `sugerir_categoria`) le pasa las categorías activas y el historial, y recibe la sugerencia.

Una prueba de aptitud (`tests/rnf02_nada_sale_del_dispositivo.rs`) falla si el crate gana cualquier dependencia normal o de compilación, según `cargo tree`, o si su código nombra red (`std::net`, sockets, `reqwest`, `hyper`, `tokio`), procesos externos, `extern`, Tauri o SQLite. Las dependencias de pruebas sí se permiten, porque no viajan en la aplicación. Además, el crate prohíbe el código `unsafe` (`#![forbid(unsafe_code)]`).

### Entrada y salida

```rust
// Solo categorías de gasto, no archivadas (ni eliminadas)
CategoriaActiva { id, nombre, padre_id: Option<String> }

// En el orden determinista del libro, del más viejo al más nuevo
GastoHistorial { nota, categoria_id }

let mut indice = IndiceSugerencias::construir(historial); // una vez
indice.agregar(gasto);                                     // al registrar un gasto a mano
indice.sugerir(texto, &categorias) -> Option<Sugerencia>   // en cada consulta

Sugerencia { categoria_id, ruta, motivo } // ruta: "Alimentación > Mercado"
```

El orden determinista es el de la Entrega 8 (momento de registro, dispositivo, id), nunca el orden de inserción local. Un gasto recién registrado se agrega al final, como el más reciente.

La ruta se arma con la lista de categorías activas de cada consulta. Así, renombrar una categoría se ve de inmediato y archivarla la saca de las sugerencias sin reconstruir el índice.

### Qué entra al historial (decisión del equipo)

Solo los gastos registrados a mano con nota. No entran las partes de gastos de grupo, los gastos importados de un respaldo, los ajustes ni los eventos que llegan por sincronización. Ese filtro lo aplica quien arma el historial; el crate confía en lo que recibe.

### Normalización del texto

1. Minúsculas.
2. Sin acentos, con una tabla propia: `á à â ä ã å → a`, `é è ê ë → e`, `í ì î ï → i`, `ó ò ô ö õ → o`, `ú ù û ü → u`, `ç → c`, `ý ÿ → y`.
   Las marcas de acento separadas de su letra (U+0300 a U+036F, como en un texto en forma NFD) se eliminan.
3. **La ñ se normaliza igual que los acentos (decisión del equipo):** `ñ → n`.
4. Sin signos: todo carácter que no sea letra ni dígito se vuelve un espacio (`"pizza/pasta"` queda `"pizza pasta"`). Los dígitos se conservan.
5. Espacios simples, sin espacios al principio ni al final.

`"Mercado del Sábado!"` y `"mercado del sabado"` quedan iguales: `"mercado del sabado"`.

### Palabras significativas

Son las palabras del texto normalizado con 3 caracteres o más (letras o dígitos) que no están en la lista de palabras vacías. Cada palabra cuenta una sola vez y se conserva el orden en que aparece. Las de menos de 3 letras (`de`, `el`, `la`, `en`, `y`, `a`, `al`, `mi`, `tu`, `su`) ya quedan fuera por su longitud.

**Lista de palabras vacías (decisión del equipo):** `con`, `para`, `por`, `del`, `las`, `los`, `una`, `uno`, `unos`, `unas`, `que`, `sin`, `sobre`, `entre`, `hasta`, `desde`, `hacia`, `segun`, `tras`, `como`, `pero`, `mas`, `muy`, `este`, `esta`, `estos`, `estas`, `ese`, `esa`, `esos`, `esas`, `aquel`, `aquella`, `mis`, `tus`, `sus`, `nos`, `les`, `ella`, `ellos`, `ellas`, `nuestro`, `nuestra`, `otro`, `otra`, `otros`, `otras`.

La lista solo tiene palabras gramaticales. Palabras frecuentes de compras como `pago` o `compra` sí cuentan.

### Los pasos

**Categorías archivadas (decisión del equipo).** En cada paso, las categorías que no están en la lista de activas se descartan antes de elegir. Si no queda ninguna, se pasa al paso siguiente.

**Paso 1, coincidencia exacta.** Entre los gastos cuya nota normalizada es igual al texto normalizado, gana la categoría con más gastos.

**Paso 2, palabras en común.** **"Más coincidencias" es la suma de palabras compartidas por categoría (decisión del equipo):** cada gasto del historial aporta a su categoría la cantidad de palabras significativas distintas que comparte con el texto, y gana la categoría con la suma mayor. Solo cuentan palabras completas: `merc` no coincide con `mercado`, ni `medicinas` con `medicina`.

**Empates en los pasos 1 y 2.** Gana la categoría cuyo gasto coincidente más reciente está más al final del historial. "Coincidente" quiere decir que participa en ese paso: en el paso 1, que tiene la misma nota normalizada; en el paso 2, que comparte al menos una palabra. No puede quedar un empate después de esto, porque cada gasto pertenece a una sola categoría.

**Paso 3, diccionario de fábrica.** Cada palabra clave apunta a una categoría de fábrica por su id (`cat-salud`, `cat-transporte`…), así que sigue funcionando aunque el usuario la renombre. Opcionalmente apunta también a una subcategoría por nombre:

| Palabra | Destino |
| --- | --- |
| `farmacia` | `cat-salud` |
| `gasolina` | `cat-transporte` > `"Gasolina"` |
| `mercado` | `cat-alimentacion` > `"Mercado"` |

- Si el padre tiene una subcategoría activa con ese nombre (comparado tras normalizar), se sugiere la subcategoría. Si no, se sugiere el padre si está activo. Si el padre tampoco lo está, esa palabra no sugiere nada.
- Si hay dos hermanas activas con ese nombre (duplicadas tras sincronizar), se elige la de menor id, para que el resultado sea determinista.
- Si el texto tiene varias palabras clave, gana la primera que, leyendo el texto de izquierda a derecha, lleve a una categoría activa.
- El diccionario nunca apunta a "Otros gastos" ni a categorías de ingreso.
- La lista completa está en `crates/sugerencia/src/diccionario.rs`. Sus pruebas comprueban que cada palabra ya está normalizada, es significativa y aparece una sola vez.

Con esto, en una instalación nueva, `"mercado"` ya sugiere `Alimentación > Mercado` en cuanto el usuario crea esa subcategoría, sin ningún gasto previo.

**Paso 4.** Si ningún paso decide, no hay sugerencia.

### Motivo

| Paso | Motivo |
| --- | --- |
| 1 y 2 | `la usaste en 'Mercado del sábado'`: la nota, tal como la escribió el usuario, del gasto coincidente más reciente de la categoría elegida. |
| 3 | `por la palabra 'farmacia'` |

### Rendimiento

El índice guarda dos tablas en memoria:

- texto normalizado → categoría → (cantidad de gastos, gasto más reciente);
- palabra significativa → categoría → (cantidad de gastos, gasto más reciente).

Construirlo es una sola pasada por el historial. Cada consulta depende de la cantidad de palabras del texto y de categorías, no del tamaño del historial, y `agregar` solo actualiza las entradas del gasto nuevo. Los ids de categoría se guardan una sola vez y cada clave tiene una lista corta de usos, no otro mapa, para reservar poca memoria al construir. El debounce mientras se escribe lo pone el comando, no el crate.

**Medición** (`tests/rendimiento_50000.rs`, Ryzen 5 5500U): 50.000 gastos generados de 1 a 4 palabras, 60 categorías y 89 consultas, una por cada tecla de cinco notas.

| | Release | Debug |
| --- | --- | --- |
| Construir el índice | unos 90 ms | unos 440 ms |
| Peor consulta | unos 30 µs | unos 190 µs |
| Agregar un gasto | unos 2 µs | unos 20 µs |

La prueba exige que cada consulta y `agregar` tarden menos de 200 ms, y en release también construir. Construir es lo único que se acerca a la meta, así que el índice se arma al abrir la aplicación, o en segundo plano, y no al escribir la primera letra. En un teléfono se espera un tiempo varias veces mayor (no medido).

## Alternativas consideradas

1. **Recorrer el historial en cada consulta:** es lo más simple, pero son 50.000 gastos normalizados en cada tecla, y la meta de 200 ms también tiene que cumplirse en teléfonos.
2. **Columnas generadas o FTS5 en SQLite:** ataría el algoritmo a infraestructura, obligaría a repetir las reglas en memoria para el adaptador de prueba y no se podría probar como función pura.
3. **Un clasificador estadístico (Naive Bayes, TF-IDF):** no sigue el orden de pasos que fija la especificación y su motivo sería difícil de explicar al usuario.
4. **Un modelo de lenguaje o un servicio externo:** está fuera del alcance (sección 2.7) y enviaría el texto de las compras fuera del dispositivo (RNF-02, INV-16).
5. **El crate `unicode-normalization` (NFD sin marcas diacríticas):** cubre todos los alfabetos, pero agrega una dependencia. La aplicación está en español y la tabla propia cubre sus acentos y los latinos más comunes.
6. **Depender de `dominio` para los tipos (`IdCategoria`):** ataría el crate al dominio. Con tipos propios se prueba solo, como `division`, y pasar de un tipo al otro es trivial.
7. **Desempatar por la categoría usada más recientemente en todo el historial:** una categoría usada ayer para algo sin relación le ganaría a la que coincidió con el texto, y el motivo no podría citar una nota que coincida.

## Consecuencias

- `"año"` y `"ano"` se vuelven iguales tras normalizar. Lo aceptamos: en notas de compras casi nunca cambia la categoría.
- Mientras el usuario escribe una palabra a medias no hay coincidencia por esa palabra; aparece al completarla. Los plurales no coinciden con el singular, salvo que el diccionario tenga las dos formas.
- El historial del usuario siempre le gana al diccionario: si corrige una sugerencia, la próxima vez el paso 1 o el 2 eligen su categoría antes de llegar al diccionario.
- El crate confía en su entrada: si recibe una categoría archivada como activa o un gasto que no debía estar en el historial, lo usa. Los filtros se prueban donde se arma la entrada.
- El índice vive en memoria y se reconstruye al abrir la aplicación. Su tamaño crece con las notas del historial.
- Los ids de las categorías de fábrica no pueden cambiar, porque el diccionario depende de ellos. Una prueba del crate busca esos ids en el código de `aplicacion` y falla si alguno desaparece. Cambiar el diccionario requiere una versión nueva de la aplicación.
