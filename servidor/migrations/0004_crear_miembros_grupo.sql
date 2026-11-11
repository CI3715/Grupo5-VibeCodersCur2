-- Relación usuario-grupo: rol y estado de la invitación (Entrega 6).
--
-- La clave primaria compuesta (grupo_id, usuario_id) es la restricción
-- "clave única (grupo, usuario)" del enunciado: no hace falta un índice
-- único aparte.

CREATE TABLE miembros_grupo (
    grupo_id            TEXT NOT NULL REFERENCES grupos (id),
    usuario_id           TEXT NOT NULL REFERENCES usuarios (id),
    rol                  TEXT NOT NULL
        CHECK (rol IN ('administrador', 'miembro')),
    estado_invitacion    TEXT NOT NULL
        CHECK (estado_invitacion IN ('invitado', 'aceptado', 'rechazado')),
    fecha_alta           TIMESTAMPTZ NOT NULL DEFAULT now(),
    fecha_actualizacion  TIMESTAMPTZ NOT NULL DEFAULT now(),

    PRIMARY KEY (grupo_id, usuario_id)
);

-- "grupos por miembro": listar los grupos de un usuario busca por
-- usuario_id, no por grupo_id (que ya está cubierto por la clave primaria).
CREATE INDEX miembros_grupo_usuario_idx ON miembros_grupo (usuario_id);
