-- Grupos de gastos compartidos (Entrega 6).
--
-- INV-16: moneda y montos son solo metadatos del grupo/gasto compartido;
-- esto no es el libro personal (cuentas/saldos/movimientos/tasas siguen
-- siendo exclusivamente locales).

CREATE TABLE grupos (
    id              TEXT PRIMARY KEY,
    nombre          TEXT NOT NULL,
    descripcion     TEXT,
    moneda          CHAR(3) NOT NULL,
    -- Texto libre ("fecha o actividad" del enunciado): fecha del evento o
    -- descripción libre (ej. "Viaje a Mérida, marzo"). Daniela puede
    -- acotar el formato si su caso de uso necesita una fecha real.
    fecha_actividad TEXT,
    creador_id      TEXT NOT NULL REFERENCES usuarios (id),
    fecha_alta      TIMESTAMPTZ NOT NULL DEFAULT now()
);
