'use client';

import { useState } from 'react';
import { crearMoneda, type MonedaCatalogo } from '../services/cambioService';
import { aErrorCampo } from '../services/movimientosService';
import { Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  onCerrar: () => void;
  onCreada: (moneda: MonedaCatalogo) => void;
}

const CAMPOS = ['codigo', 'nombre', 'simbolo', 'decimales'];
// El dominio admite de 0 a 8 decimales; con un selector no se puede escribir otro valor.
const OPCIONES_DECIMALES = [0, 1, 2, 3, 4, 5, 6, 7, 8];

export default function FormularioMoneda({ onCerrar, onCreada }: Props) {
  const [codigo, setCodigo] = useState('');
  const [nombre, setNombre] = useState('');
  const [simbolo, setSimbolo] = useState('');
  const [decimales, setDecimales] = useState(2);
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrores({});
    setEnviando(true);
    try {
      onCreada(await crearMoneda({ codigo: codigo.trim(), nombre: nombre.trim(), simbolo: simbolo.trim(), decimales }));
    } catch (err) {
      const { campo, mensaje } = aErrorCampo(err);
      setErrores({ [CAMPOS.includes(campo) ? campo : 'general']: mensaje });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <Modal titulo="Nueva moneda">
      <ErrorGeneral mensaje={errores.general} />

      <form onSubmit={handleSubmit} className="space-y-4">
        <div className="grid grid-cols-2 gap-3">
          <Campo etiqueta="Código" error={errores.codigo} htmlFor="moneda-codigo">
            <input
              id="moneda-codigo"
              type="text"
              autoFocus
              value={codigo}
              onChange={(e) => setCodigo(e.target.value.toUpperCase())}
              placeholder="Ej. COP"
              maxLength={5}
              className={claseControl(errores.codigo)}
            />
          </Campo>

          <Campo etiqueta="Símbolo" error={errores.simbolo} htmlFor="moneda-simbolo">
            <input
              id="moneda-simbolo"
              type="text"
              value={simbolo}
              onChange={(e) => setSimbolo(e.target.value)}
              placeholder="Ej. $"
              className={claseControl(errores.simbolo)}
            />
          </Campo>
        </div>

        <Campo etiqueta="Nombre" error={errores.nombre} htmlFor="moneda-nombre">
          <input
            id="moneda-nombre"
            type="text"
            value={nombre}
            onChange={(e) => setNombre(e.target.value)}
            placeholder="Ej. Peso colombiano"
            className={claseControl(errores.nombre)}
          />
        </Campo>

        <Campo etiqueta="Decimales" error={errores.decimales} htmlFor="moneda-decimales">
          <select
            id="moneda-decimales"
            value={decimales}
            onChange={(e) => setDecimales(Number(e.target.value))}
            className={claseControl(errores.decimales)}
          >
            {OPCIONES_DECIMALES.map((n) => (
              <option key={n} value={n}>
                {n === 0 ? '0 (sin decimales)' : n}
              </option>
            ))}
          </select>
        </Campo>

        <Botones onCancelar={onCerrar} textoConfirmar="Crear moneda" enviando={enviando} />
      </form>
    </Modal>
  );
}
