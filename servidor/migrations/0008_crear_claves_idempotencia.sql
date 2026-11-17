-- Claves de idempotencia para POST /grupos/{id}/gastos (Entrega 7).
--
-- `huella` es un hash de los datos relevantes de la petición original
-- (lo calcula quien construye el caso de uso, no este esquema): permite
-- distinguir un reintento legítimo (misma clave, misma huella -> 200 con
-- el gasto ya creado) de un uso incorrecto de la clave (misma clave, otra
-- huella -> 409).
CREATE TABLE claves_idempotencia (
    usuario_id  TEXT NOT NULL REFERENCES usuarios (id),
    clave       TEXT NOT NULL,
    huella      TEXT NOT NULL,
    gasto_id    TEXT NOT NULL REFERENCES gastos_grupo (id),
    creada_en   TIMESTAMPTZ NOT NULL DEFAULT now(),

    PRIMARY KEY (usuario_id, clave)
);
