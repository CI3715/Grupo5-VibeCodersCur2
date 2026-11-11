-- Gastos registrados en un grupo (Entrega 6).
--
-- NUMERIC(19, 2), nunca REAL/FLOAT: cubre con margen el máximo que acepta
-- crates/division (999.999.999.999.999,99 = 17 dígitos + 2 decimales).

CREATE TABLE gastos_grupo (
    id          TEXT PRIMARY KEY,
    grupo_id    TEXT NOT NULL REFERENCES grupos (id),
    autor_id    TEXT NOT NULL REFERENCES usuarios (id),
    concepto    TEXT NOT NULL,
    monto       NUMERIC(19, 2) NOT NULL CHECK (monto > 0),
    fecha       TIMESTAMPTZ NOT NULL,
    pagador_id  TEXT NOT NULL REFERENCES usuarios (id),
    tipo_regla  TEXT NOT NULL
        CHECK (tipo_regla IN ('iguales', 'porcentajes', 'montos')),
    fecha_alta  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- "gastos por grupo": listar los gastos de un grupo.
CREATE INDEX gastos_grupo_grupo_idx ON gastos_grupo (grupo_id);
