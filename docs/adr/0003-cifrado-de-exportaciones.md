# ADR 0003: Cifrado de la exportación y de los lotes de sincronización

- **Estado:** aceptada
- **Fecha:** 2026-11-25

## Contexto

La Entrega 8 permite respaldar el libro en un archivo y sincronizarlo entre dispositivos propios a través de un repositorio Git o de una carpeta que mantiene otro servicio (Syncthing, Dropbox, Google Drive). En ambos casos el archivo queda en un lugar que la aplicación no controla, así que RF-INT-06 exige que, sin la frase de paso, no revele ningún dato del libro, y que una frase incorrecta o un archivo alterado produzcan un error claro sin tocar el libro.

La especificación fija el marco:

- clave derivada de la frase con `Argon2id` y una sal aleatoria nueva en cada exportación;
- cifrado autenticado con `AES-256-GCM` o `XChaCha20-Poly1305` y un nonce aleatorio;
- una parte en claro (formato, versión, parámetros, sal y nonce) que no revele nada del libro;
- los lotes de la sincronización usan el mismo formato y la misma frase, así que habrá muchos archivos cifrados con la misma frase, cada uno con su propia sal.

La aplicación corre en computadoras y en teléfonos (Tauri para Android), y la derivación se ejecuta cada vez que se exporta, se importa o se lee o escribe un lote.

El cifrado vive en `crates/cifrado`, un crate sin dependencias del proyecto: recibe y devuelve bytes y no conoce el libro ni los eventos. La aplicación lo usa a través de un puerto de la capa de aplicación (Guía 2.3).

## Decisión

### Algoritmo: XChaCha20-Poly1305

Usamos la implementación de RustCrypto (`chacha20poly1305` 0.11), auditada por NCC Group sin hallazgos significativos.

- **Nonce de 192 bits.** Generado al azar, la probabilidad de repetirlo es despreciable sin importar cuántos archivos se cifren. El nonce de 96 bits de AES-GCM obliga a vigilar ese límite. Hoy no sería un problema, porque cada archivo tiene su propia clave, pero XChaCha20 lo elimina también si en el futuro se reutiliza una clave entre lotes (ver Consecuencias).
- **Tiempo constante en software.** ChaCha20 solo usa sumas, rotaciones y XOR. AES necesita instrucciones del procesador (AES-NI, ARMv8 Crypto) para ser rápido y seguro frente a ataques de tiempo, y no todos los teléfonos de gama baja las tienen.
- **Etiqueta de autenticación** Poly1305 de 128 bits.

### Derivación de la clave: Argon2id

Usamos `argon2` 0.5, la misma librería del hasher de contraseñas del servidor, con la versión 0x13 de Argon2id y estos parámetros:

| Parámetro | Valor | Motivo |
| --- | --- | --- |
| Memoria (`m`) | 64 MiB | Segunda opción recomendada de la RFC 9106 (sección 4), apta para equipos con poca memoria; supera todos los mínimos de OWASP (19 MiB con t=2). |
| Iteraciones (`t`) | 3 | Igual que la RFC 9106 para 64 MiB. |
| Paralelismo (`p`) | 1 | La implementación de RustCrypto sin la característica `parallel` calcula los carriles en secuencia: `p=4` no costaría más tiempo ni más memoria, solo reparte la misma memoria en cuatro carriles. OWASP recomienda `p=1`. |
| Sal | 16 bytes aleatorios, nueva en cada archivo | Los 128 bits que recomienda la RFC 9106. |
| Clave | 32 bytes | La que pide XChaCha20-Poly1305. Se borra de la memoria al terminar (`zeroize`). |

**Medición** (Ryzen 5 5500U, compilación release): unos 150 ms por derivación, tanto al cifrar como al descifrar. Cifrar un contenido de 10 MB, que equivale a unos 50.000 eventos, solo suma unos 35 ms: el costo lo domina la derivación.

En compilación debug, Argon2 sin optimizar tarda unos 3,4 s por derivación. Por eso el `Cargo.toml` raíz compila `argon2` y `blake2` con `opt-level = 3` también en el perfil dev, y con eso `tauri dev` vuelve a unos 150 ms.

En un teléfono de gama media se espera un tiempo varias veces mayor (no medido).

**Los parámetros van en la cabecera.** Así se pueden subir en el futuro sin romper archivos viejos. Al leer, `descifrar` solo acepta valores dentro de unos topes (memoria hasta 1 GiB, hasta 10 iteraciones, paralelismo hasta 4), para que un archivo manipulado no haga que la aplicación reserve memoria o tiempo sin límite.

**Frase de paso:** al cifrar se exigen al menos 12 caracteres, contados como caracteres Unicode y no como bytes. Al descifrar no se valida la longitud.

### Formato del archivo (versión 1)

Es un archivo de texto con dos líneas:

```
{"formato":"cuentas-claras-cifrado","version":1,"kdf":"argon2id","params":{"memoria_kib":65536,"iteraciones":3,"paralelismo":1},"sal":"62dzW9wCooeid1UNBHbJiQ==","algoritmo":"xchacha20-poly1305","nonce":"1D7iQr/RuR6uWFcXQjR0HBR1hYD1rH1N"}
<contenido cifrado + etiqueta, en base64 estándar con relleno>
```

- **Cabecera:** la primera línea es JSON en claro y solo tiene esas siete claves. La fecha de exportación y la cantidad de eventos van dentro del contenido cifrado, en el encabezado del libro.
- **Nombre del formato:** `cuentas-claras-cifrado` es distinto de `cuentas-claras-libro`, el de la exportación sin cifrar, para que no se confundan.
- **La cabecera va autenticada.** Sus bytes exactos se pasan como datos asociados (AAD) del cifrado autenticado. Cualquier cambio en ella, aunque no altere su significado, hace fallar la verificación.
- **Saltos de línea de Windows:** se aceptan `\n` y `\r\n`, porque Git en Windows puede convertir los saltos de línea al hacer checkout.

**Errores:**

| Error | Cuándo |
| --- | --- |
| `ArchivoInvalido` | El archivo no es nuestro: no tiene cabecera, no es JSON o el `formato` es otro. |
| `VersionNoSoportada { encontrada, soportada }` | El formato es el nuestro pero la versión no se puede leer. |
| `FraseIncorrectaOArchivoDanado` | Cualquier otro problema: frase incorrecta, base64 roto, sal o parámetros manipulados, autenticación fallida. Se muestra "Frase de paso incorrecta o archivo dañado." |
| `FraseMuyCorta` | Solo al cifrar. |

No se distingue entre frase incorrecta y archivo alterado: el cifrado autenticado no puede saber cuál de las dos ocurrió, y distinguirlas daría pistas a quien manipule el archivo.

## Alternativas consideradas

1. **AES-256-GCM:** la especificación lo permite y es más rápido en equipos con aceleración por hardware. Lo descartamos por el nonce de 96 bits y por depender del hardware para ser rápido en tiempo constante. Para un libro personal no hay diferencia medible: la derivación cuesta 150 ms y el cifrado de 10 MB unos 35 ms.
2. **scrypt o PBKDF2:** la especificación pide Argon2id. Además, PBKDF2 no exige mucha memoria, así que probar frases en una GPU sale barato.
3. **El formato `age` (crate `age`):** es un formato establecido y revisado, pero cifra con frase usando scrypt, no Argon2id, y su cabecera no es la que acordó el equipo (formato, versión, parámetros, sal y nonce legibles). También agrega más dependencias.
4. **Formato binario (cabecera más bytes sin codificar):** ocupa un 25 % menos. Lo descartamos porque el texto se puede abrir en un editor sin problemas (paso 1 de la demostración) y viaja sin cambios por correo o al copiar y pegar. El 33 % extra de base64 no importa con los tamaños de un libro personal.
5. **Un único objeto JSON con un campo `contenido`:** para autenticar la cabecera habría que serializarla siempre igual, carácter por carácter. Con dos líneas, los bytes exactos de la primera línea son los datos autenticados.
6. **Cabecera sin autenticar:** cambiar la sal o los parámetros igual haría fallar el descifrado, porque cambia la clave, pero un cambio en los textos `kdf`, `algoritmo` o en el formato del JSON pasaría sin detectarse. Autenticarla no cuesta nada.

## Consecuencias

- **Lo que se ve sin la frase:** que es un archivo cifrado de Cuentas Claras, los parámetros, la sal, el nonce y el tamaño aproximado, porque el contenido cifrado mide lo mismo que el original más 16 bytes. El tamaño permite estimar cuántos eventos tiene el libro. Lo aceptamos: rellenar el archivo para ocultarlo queda fuera del alcance.
- **Una frase olvidada no se puede recuperar** (fuera del alcance según la sección 2.9). La pantalla de exportación lo advierte.
- **Costo de la sincronización:** cada lote cuesta una derivación de Argon2, unos 150 ms en release. La primera sincronización de un dispositivo nuevo que lee N lotes tarda unos N × 150 ms. Si eso molesta, se puede resolver con una versión 2 del formato, por ejemplo con una clave por dispositivo y destino y un nonce aleatorio por lote, que XChaCha20 permite sin riesgo. Los archivos de la versión 1 se seguirían leyendo, porque la versión va en la cabecera.
- **Cambios futuros:** cambiar de algoritmo o de derivación es una versión nueva del formato. Las versiones anteriores se siguen leyendo mientras el código las soporte.
- **Perfil dev:** el `Cargo.toml` raíz compila `argon2` y `blake2` optimizados en dev. Eso también acelera el hasher de contraseñas del servidor en desarrollo, y no cambia nada en release.
- **Pruebas rápidas:** las pruebas usan parámetros mínimos (`ParametrosKdf::nuevos(8, 1, 1)`) y la suite del crate corre en menos de un segundo. Los de producción son `ParametrosKdf::RECOMENDADOS`.
