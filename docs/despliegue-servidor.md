# Cómo desplegar el servidor (Render + Neon)

> Guía paso a paso para quien tenga que desplegar o redesplegar el
> servidor. Ver la decisión y las razones en
> [ADR 0005](./adr/0005-proveedor-de-despliegue-del-servidor.md).

## 1. Crear la base de datos en Neon

1. Entrar a [neon.tech](https://neon.tech) y crear una cuenta (sin tarjeta
   de crédito).
2. Crear un proyecto nuevo. La región no importa para este proyecto, pero
   conviene elegir una cercana a la región del servicio de Render del
   paso 2 (menos latencia entre cómputo y base de datos).
3. En el panel del proyecto, copiar la cadena de conexión **directa**
   (no la que dice "pooled connection" / PgBouncer): las migraciones del
   servidor corren en cada arranque y necesitan la conexión directa (ver
   ADR 0005). Se ve algo así:
   ```
   postgres://usuario:contraseña@ep-xxxx.region.aws.neon.tech/neondb?sslmode=require
   ```
4. Si la base por defecto no se llama `cuentas_claras`, no hace falta
   renombrarla: cualquier nombre de base funciona, `DATABASE_URL` ya
   incluye cuál es.
5. Guardar esa cadena de conexión completa: es el valor de `DATABASE_URL`
   del paso 3.

## 2. Crear el servicio en Render

1. Entrar a [render.com](https://render.com) y crear una cuenta (sin
   tarjeta de crédito).
2. Conectar la cuenta de GitHub del repositorio.
3. **Nuevo servicio → Web Service**, y elegir "Deploy from a Blueprint"
   apuntando al `render.yaml` de la raíz del repositorio (Render lo
   detecta solo). Si se prefiere crearlo a mano en vez de usar el
   blueprint:
   - Runtime: **Docker**.
   - Dockerfile path: `servidor/Dockerfile`.
   - Docker build context: `.` (la raíz del repositorio: el servidor es
     parte de un workspace de Cargo y necesita ver `crates/`).
   - Plan: **Free**.
   - Health check path: `/ping`.
4. En la pestaña **Environment** del servicio, agregar:
   - `DATABASE_URL`: la cadena de conexión directa de Neon del paso 1.
   - `JWT_SECRETO`: un secreto nuevo, generado con, por ejemplo:
     ```bash
     openssl rand -base64 48
     ```
     No reusar el valor de ejemplo de `servidor/.env.example` ni el que
     se use en desarrollo local.
   - `JWT_VIGENCIA_MINUTOS`: `60` (o el valor que se prefiera).
   - `PORT` **no** se declara: Render la define sola y el servidor ya la
     lee (`servidor/src/configuracion.rs`).
5. Desplegar. El primer build tarda varios minutos (compila Rust en
   release, con `git2`/`rusqlite` incluidos).

## 3. Verificar que las migraciones se aplicaron

Las migraciones (`servidor/migrations`) se aplican solas al arrancar
(`sqlx::migrate!`, ver ADR 0002). En los logs del servicio en Render,
buscar que no haya errores de migración durante el arranque. Si hace
falta confirmar a mano, conectarse a la base de Neon (botón "Connect" en
su panel, o cualquier cliente de Postgres) y verificar que exista la
tabla `_sqlx_migrations` con una fila por migración.

## 4. Probar el servicio desplegado

Con `<servicio>` como el subdominio que Render asignó (se ve en el panel,
por ejemplo `cuentas-claras-servidor`):

```bash
curl https://<servicio>.onrender.com/ping
```

Debe responder con JSON y `"estado":"ok"`. Si el servicio estaba dormido,
esta primera petición puede tardar bastante (ver "Calentar el servidor"
abajo) — no es un error, es el arranque en frío.

Después, probar registro e inicio de sesión por HTTPS (mismas rutas que
en local, pero contra la URL pública):

```bash
curl -X POST https://<servicio>.onrender.com/usuarios \
  -H "Content-Type: application/json" \
  -d '{"nombre_usuario":"prueba","nombre_visible":"Prueba","correo":"prueba@ejemplo.com","contrasena":"contrasena-de-prueba"}'

curl -X POST https://<servicio>.onrender.com/sesiones \
  -H "Content-Type: application/json" \
  -d '{"correo":"prueba@ejemplo.com","contrasena":"contrasena-de-prueba"}'
```

(Campos según `servidor/src/routes/usuarios.rs` y `servidor/src/routes/sesiones.rs`; revisar ahí si cambiaron desde que se escribió esta guía.)

## 5. Calentar el servidor antes de una demo

Render duerme el servicio tras un rato sin tráfico, y Neon duerme la base
de datos por su cuenta. Antes de presentar:

1. Pedir `GET /ping` (no toca la base, solo despierta a Render):
   ```bash
   curl https://<servicio>.onrender.com/ping
   ```
2. Esperar a que responda rápido en un segundo intento (confirma que
   Render ya está despierto).
3. Hacer una petición real que sí toque la base (por ejemplo, un inicio
   de sesión) para despertar también a Neon, **antes** de que el público
   vea la demo.

## 6. Síntoma → causa probable

| Síntoma | Causa probable |
|---|---|
| 502 al pedir cualquier ruta, justo después de desplegar | El servidor todavía está arrancando (compilando dependencias en el primer build, o esperando a Postgres). Revisar los logs del servicio en Render. |
| La primera petición tarda mucho y después todo anda rápido | Arranque en frío normal de Render y/o Neon (ver ADR 0005): no es un error, hay que calentar antes de una demo (paso 5). |
| Error de TLS / certificado al conectar a Postgres | `DATABASE_URL` sin `sslmode=require`, o se copió la cadena de conexión equivocada desde el panel de Neon. Volver a copiarla completa. |
| El servidor arranca pero las rutas que usan la base fallan todas | Revisar que `DATABASE_URL` sea la cadena **directa** de Neon, no la del pooler: el modo transacción de PgBouncer no soporta bien las migraciones ni algunas consultas. |
| Migración fallida en los logs al arrancar | Alguien modificó una migración ya aplicada en producción (las migraciones solo deben agregarse, nunca editarse) o la base de Neon quedó en un estado a medio migrar; no se resuelve "forzando" la migración — hay que revisar cuál cambió y por qué. |
| `JWT_SECRETO` ausente, el servidor no arranca | Falta esa variable en el panel de Render; el servidor se niega a arrancar sin ella en vez de usar un valor por defecto inseguro (ver `servidor/src/infraestructura/emisor_tokens_jwt.rs`). |

## Qué no hace falta tocar a mano

Las migraciones, el puerto y el tiempo de espera del pool ya están
resueltos en el código (`sqlx::migrate!`, `servidor/src/configuracion.rs`).
Lo único manual es crear las cuentas de Neon/Render y pegar los tres
valores de entorno en el panel de Render — todo lo demás (Dockerfile,
`render.yaml`, health check) ya está en el repositorio.
