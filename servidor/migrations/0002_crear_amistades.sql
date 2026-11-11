-- Amistades entre usuarios (Entrega 6).
--
-- No hay ninguna clave foránea HACIA esta tabla desde grupos/gastos, así
-- que eliminar una amistad (poner estado = 'eliminada') nunca puede
-- arrastrar grupos ni gastos por cascada: no existe tal cascada posible.

CREATE TABLE amistades (
    id                  TEXT PRIMARY KEY,
    emisor_id           TEXT NOT NULL REFERENCES usuarios (id),
    destinatario_id     TEXT NOT NULL REFERENCES usuarios (id),
    estado              TEXT NOT NULL
        CHECK (estado IN ('pendiente', 'aceptada', 'rechazada', 'eliminada')),
    fecha_alta          TIMESTAMPTZ NOT NULL DEFAULT now(),
    fecha_actualizacion TIMESTAMPTZ NOT NULL DEFAULT now(),

    -- Una amistad nunca es de un usuario consigo mismo.
    CHECK (emisor_id <> destinatario_id)
);

-- Dos invitaciones pendientes entre la misma pareja, en cualquier sentido,
-- quedan prohibidas: LEAST/GREATEST normaliza el par sin importar quién
-- invitó a quién, y el índice solo aplica mientras estado = 'pendiente'
-- (una vez aceptada/rechazada/eliminada, se puede volver a invitar).
CREATE UNIQUE INDEX amistades_pendiente_pareja_idx
    ON amistades (LEAST(emisor_id, destinatario_id), GREATEST(emisor_id, destinatario_id))
    WHERE estado = 'pendiente';

-- "amistades por usuario": cada lado se busca por separado porque Postgres
-- no puede usar un único índice btree para resolver un OR entre columnas.
CREATE INDEX amistades_emisor_idx ON amistades (emisor_id);
CREATE INDEX amistades_destinatario_idx ON amistades (destinatario_id);
