-- Registro de cambios por usuario (Entrega 7): cada vez que se registra un
-- gasto de grupo, se agrega un evento para cada participante, para que su
-- app pueda traerlo a su libro local. Solo crece: nunca se actualiza ni se
-- borra (INV-04/INV-14), igual que el almacén de eventos local.
--
-- `posicion` es el cursor que usa GET /cambios: BIGINT autoincremental de
-- Postgres (GENERATED ALWAYS AS IDENTITY), nunca se reutiliza ni retrocede.
-- `id` es un identificador propio del evento (no el id del gasto): lo usa
-- la app para no aplicar el mismo evento dos veces en su libro local.
--
-- `id` y los ids de usuario/gasto se guardan como TEXT, igual que el resto
-- del esquema (usuarios.id, gastos_grupo.id, etc.), aunque su valor sea un
-- UUID — no usamos el tipo nativo UUID de Postgres en ningún otro lado.
CREATE TABLE registro_cambios (
    posicion    BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id          TEXT NOT NULL UNIQUE,
    usuario_id  TEXT NOT NULL REFERENCES usuarios (id),
    tipo        TEXT NOT NULL,
    datos       JSONB NOT NULL,
    gasto_id    TEXT NOT NULL REFERENCES gastos_grupo (id),
    creado_en   TIMESTAMPTZ NOT NULL DEFAULT now(),

    -- El mismo gasto no puede generar dos eventos al mismo usuario.
    CONSTRAINT registro_cambios_usuario_gasto_unico UNIQUE (usuario_id, gasto_id)
);

-- GET /cambios siempre filtra por usuario y pagina por posición.
CREATE INDEX registro_cambios_usuario_posicion_idx ON registro_cambios (usuario_id, posicion);

CREATE FUNCTION registro_cambios_rechazar_modificacion() RETURNS TRIGGER AS $$
BEGIN
    RAISE EXCEPTION 'registro_cambios es de solo-inserción: % no permitido', TG_OP;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER registro_cambios_sin_update
BEFORE UPDATE ON registro_cambios
FOR EACH ROW EXECUTE FUNCTION registro_cambios_rechazar_modificacion();

CREATE TRIGGER registro_cambios_sin_delete
BEFORE DELETE ON registro_cambios
FOR EACH ROW EXECUTE FUNCTION registro_cambios_rechazar_modificacion();
