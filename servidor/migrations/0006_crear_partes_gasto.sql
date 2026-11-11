-- Parte de un gasto que le corresponde a cada participante (Entrega 6).
--
-- `valor_indicado` es el porcentaje o monto que se pidió al crear el gasto
-- (vacío en partes iguales); `monto_final` es siempre el resultado de
-- crates/division::dividir, ya con el residuo aplicado.

CREATE TABLE partes_gasto (
    gasto_id        TEXT NOT NULL REFERENCES gastos_grupo (id),
    usuario_id      TEXT NOT NULL REFERENCES usuarios (id),
    valor_indicado  NUMERIC(19, 2),
    monto_final     NUMERIC(19, 2) NOT NULL,
    con_residuo     BOOLEAN NOT NULL,

    PRIMARY KEY (gasto_id, usuario_id)
);
