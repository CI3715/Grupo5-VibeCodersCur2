'use client';

import { useState } from 'react';
import {
  eliminarTasa,
  formatearFecha,
  formatearValor,
  separarPar,
  type TasaHistorial,
} from '../services/cambioService';
import { aErrorCampo } from '../services/movimientosService';
import { Botones, ErrorGeneral, Modal } from './formulario';

interface Props {
  par: string;
  tasa: TasaHistorial;
  onCerrar: () => void;
  onEliminada: () => void;
}

/** Confirmación antes de eliminar. La tasa no se borra del libro: se registra
 *  que fue eliminada y deja de usarse para consolidar. */
export default function DialogoEliminarTasa({ par, tasa, onCerrar, onEliminada }: Props) {
  const [error, setError] = useState<string>();
  const [enviando, setEnviando] = useState(false);
  const [origen, destino] = separarPar(par);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setEnviando(true);
    try {
      await eliminarTasa(tasa.id);
      onEliminada();
    } catch (err) {
      setError(aErrorCampo(err).mensaje);
    } finally {
      setEnviando(false);
    }
  };

  return (
    <Modal titulo="¿Eliminar esta tasa?">
      <ErrorGeneral mensaje={error} />

      <form onSubmit={handleSubmit} className="space-y-4">
        <div className="bg-slate-50 border border-slate-200 rounded-xl p-4 text-sm space-y-1">
          <p className="font-semibold text-slate-900">
            1 {origen} = {formatearValor(tasa.valor)} {destino}
          </p>
          <p className="text-slate-600">
            {formatearFecha(tasa.fecha)} · {tasa.fuente}
          </p>
        </div>
        <p className="text-sm text-slate-600">
          Dejará de usarse para calcular el patrimonio. Si una fecha dependía de ella, se usará otra tasa
          anterior o se avisará que falta.
        </p>

        <Botones onCancelar={onCerrar} textoConfirmar="Eliminar tasa" enviando={enviando} peligro />
      </form>
    </Modal>
  );
}

