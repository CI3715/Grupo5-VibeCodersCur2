# Imagen del servidor de Cuentas Claras para producción (Render + Neon;
# ver docs/adr/0005-proveedor-de-despliegue-del-servidor.md).
#
# Build desde la raíz del repositorio (el servidor es parte de un workspace
# de Cargo: necesita ver crates/* por ruta relativa, no alcanza con el
# contenido de servidor/ solo):
#   docker build -f servidor/Dockerfile -t cuentas-claras-servidor .

# --- Etapa de compilación ----------------------------------------------------
FROM rust:1.90-slim AS build

# git2 (libgit2 y OpenSSL "vendored", ver Cargo.toml de infraestructura) y
# rusqlite ("bundled") compilan su propio código C/C++ dentro del crate:
# hace falta un compilador y cmake, no una base de datos ni un libgit2
# instalados en la imagen.
RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential cmake pkg-config perl \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /build

# Todo el workspace: `servidor` depende de `crates/infraestructura` (y esta
# de `crates/aplicacion`/`crates/dominio`) por ruta relativa, así que Cargo
# necesita ver el workspace completo para resolver, aunque solo compilemos
# el paquete del servidor.
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY servidor ./servidor
# cliente/src-tauri es miembro del workspace pero el servidor no lo usa:
# no se compila (no es dependencia de serv_cuentas_claras), pero Cargo
# necesita poder resolver el manifiesto de todo el workspace, y un `[lib]`
# con su `src/lib.rs` ausente hace fallar esa resolución aunque no se use.
COPY cliente/src-tauri ./cliente/src-tauri

# Las migraciones de servidor/migrations se incrustan en el binario en
# tiempo de compilación (macro sqlx::migrate!): no hace falta copiarlas a
# la imagen final ni tener Postgres disponible durante el build (ver
# docs/adr/0002-base-de-datos-del-servidor.md).
RUN cargo build --release -p serv_cuentas_claras

# --- Etapa final --------------------------------------------------------------
# Imagen mínima: solo el binario ya compilado y los certificados para TLS
# hacia Neon (sslmode=require).
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /app servidor

WORKDIR /app
COPY --from=build /build/target/release/serv_cuentas_claras ./serv_cuentas_claras
# El proceso escribe device_id.txt junto al binario (ver main.rs): el
# usuario sin privilegios necesita poder escribir en /app, no solo leerlo.
RUN chown -R servidor:servidor /app
USER servidor

# Documentación del puerto por defecto de desarrollo; en Render el puerto
# real llega por la variable de entorno PORT (ver servidor/src/configuracion.rs).
EXPOSE 8000

CMD ["./serv_cuentas_claras"]
