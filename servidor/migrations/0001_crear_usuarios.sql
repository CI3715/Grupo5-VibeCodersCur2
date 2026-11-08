-- Tabla de usuarios del servidor (Entrega 5).
--
-- INV-16: esta es la ÚNICA tabla del servidor. Nada de cuentas, saldos,
-- movimientos ni tasas: todo eso sigue siendo exclusivamente local, en el
-- SQLite de cada dispositivo (ver docs/adr/0002-base-de-datos-del-servidor.md).

CREATE TABLE usuarios (
    id              TEXT PRIMARY KEY,
    nombre_usuario  TEXT NOT NULL UNIQUE,
    nombre_visible  TEXT NOT NULL,
    -- Guardado ya normalizado a minúsculas por el dominio
    -- (Usuario::validar_datos_registro / normalizar_correo).
    correo          TEXT NOT NULL,
    hash_contrasena TEXT NOT NULL,
    fecha_alta      TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Defensa en profundidad: aunque el dominio ya normaliza el correo antes de
-- guardar, el índice único se arma sobre lower(correo) para que Postgres
-- rechace un duplicado "en otras mayúsculas" incluso si algo llegara a esta
-- tabla sin pasar por esa normalización.
CREATE UNIQUE INDEX usuarios_correo_lower_idx ON usuarios (lower(correo));
