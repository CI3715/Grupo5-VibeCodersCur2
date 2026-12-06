# ADR 0005: Proveedor de despliegue del servidor (Render + Neon)

- **Estado:** aceptada
- **Fecha:** 2026-12-05

## Contexto

Hasta la Entrega 9, el servidor (autenticación, amistades, grupos, gastos compartidos y el registro de cambios) solo corría en local, contra el Postgres de `docker-compose.yml` o contra una base de desarrollo en Neon (ADR 0002). La Entrega 10 pide que el servidor quede accesible en una URL pública real, por HTTPS (RNF-06), para que la demo final y el cliente instalado puedan usarlo sin que cada evaluador tenga que levantarlo a mano.

RES-04 exige que esto no cueste dinero ni pida una tarjeta de crédito: el proyecto es académico y no hay presupuesto ni facturación detrás. La base de datos (Neon) ya estaba decidida desde la ADR 0002; esta ADR decide dónde corre el **cómputo** (el binario del servidor) y cómo se conecta a esa base en producción.

## Decisión

**Render**, en su plan gratuito, para correr el binario del servidor como un servicio web Docker, conectado a **Neon** (ya elegido en la ADR 0002) como base de datos.

- **Por qué separar cómputo (Render) de base de datos (Neon) en vez de un solo proveedor con todo incluido:** mantiene la base de datos portable — si el cómputo cambia de proveedor en el futuro, `DATABASE_URL` es la única cosa que cambia. Además, los niveles gratuitos de cómputo con Postgres administrado "todo en uno" (por ejemplo, Render Postgres) son más limitados o de duración fija que los niveles gratuitos de un proveedor especializado como Neon.
- **Por qué Render para el cómputo:** admite desplegar directamente desde un `Dockerfile` (igual que correríamos la imagen en cualquier otro lado — nada específico de Render en el código del servidor), tiene un plan gratuito sin tarjeta de crédito, y da HTTPS automático en el dominio `*.onrender.com` sin configuración de certificados de nuestra parte.
- **Consecuencia que hay que asumir y mitigar (no es gratis en tiempo, aunque sea gratis en dinero):** el plan gratuito de Render pone el servicio a dormir después de un rato sin tráfico, y la primera petición después de eso tarda en responder mientras arranca de nuevo (verificar en la página de Render el tiempo exacto de inactividad y de arranque: no lo fijamos nosotros, y cambia con el proveedor). Neon, en su nivel gratuito, también entra en reposo (*scale-to-zero*) de forma independiente del cómputo, con su propio tiempo de espera para la primera conexión después de dormir. Cuando los dos están dormidos a la vez, la primera petición real puede tardar la suma de ambos tiempos.
  - **Mitigación:** `GET /ping` no toca la base de datos, así que sirve para "calentar" el servidor (despertar a Render) sin esperar también a que Neon despierte; para una demo, conviene golpear primero `/ping` y, con el servidor ya despierto, hacer una petición real (por ejemplo, iniciar sesión) para despertar también a Neon, **antes** de empezar la presentación. El paso a paso está en `docs/despliegue-servidor.md`.
  - El tiempo de espera del pool de conexiones a Postgres (`servidor/src/configuracion.rs`, `ESPERA_POOL`) se puso generoso a propósito para tolerar ese arranque en frío de Neon sin que el servidor se caiga al recibir la primera petición real.
- **Límites del nivel gratuito** (de cómputo en Render y de almacenamiento en Neon): no los fijamos nosotros y pueden cambiar; **verificar en la página de cada proveedor** antes de depender de un número específico, en vez de asumir una cifra desactualizada.

## Alternativas consideradas

1. **Fly.io:** descartada para esta entrega — su plan gratuito ha cambiado de condiciones varias veces en los últimos años y en algunos momentos pidió una tarjeta de crédito aunque el uso final fuera gratuito, lo que choca directo con RES-04.
2. **Railway:** descartada — su nivel gratuito es un crédito de uso por tiempo limitado, no un plan gratuito permanente; no sirve para un servicio que debe seguir accesible después de entregada la materia.
3. **Turso (SQLite distribuido) con algún cómputo aparte:** descartada — cambiaría el motor de base de datos del servidor de Postgres a SQLite distribuido sin ninguna necesidad funcional nueva, reabriendo una decisión (ADR 0002) ya tomada y justificada; no resuelve nada que Neon no resuelva ya.
4. **Un VPS gratuito (por ejemplo, de un nivel "siempre gratis" de algún proveedor cloud) administrado a mano:** descartada — exigiría mantener nosotros mismos el sistema operativo, los certificados HTTPS y los reinicios ante caídas, trabajo que no aporta nada a los requisitos de la entrega y que Render ya da resuelto.

## Consecuencias

- El servidor se despliega como imagen Docker (`servidor/Dockerfile`, build multi-etapa) descrita como código en `render.yaml`; no hay pasos de configuración manual en el panel de Render salvo pegar los valores de las variables de entorno marcadas `sync: false` (`DATABASE_URL`, `JWT_SECRETO`) — ningún secreto real vive en el repositorio.
- El servidor lee el puerto de la variable de entorno `PORT` y escucha en `0.0.0.0` (antes, `SERVER_ADDR` fijo a `127.0.0.1:8000`): lo exige Render, y no tiene ninguna desventaja para desarrollo local.
- `DATABASE_URL` en producción debe ser la cadena de conexión **directa** de Neon (no la del *pooler*/PgBouncer): las migraciones (`sqlx::migrate!`) corren en cada arranque del servidor y usan transacciones y bloqueos que el modo transacción de PgBouncer no soporta de forma confiable.
- Quien despliegue necesita una cuenta de Render y una de Neon (ambas gratuitas, sin tarjeta); los pasos exactos están en `docs/despliegue-servidor.md`.
- El arranque en frío (Render y/o Neon dormidos) es una limitación conocida y aceptada para un proyecto académico sin presupuesto; se mitiga calentando el servicio antes de una demo, nunca "arreglando" el plan gratuito.
