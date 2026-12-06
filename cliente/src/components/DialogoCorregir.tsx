'use client';

import { useEffect, useState } from 'react';
import {
  aErrorCampo,
  corregirMovimiento,
  previsualizarCorreccion,
  type AjusteDto,
  type PrevisualizacionCorreccion,
  type TipoMovimiento,
} from '../services/movimientosService';
import { formatearMonto } from '../utils/montos';
import { AvisoSaldoNegativo, Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  cuenta: { nombre: string; saldo: string };
  moneda: { simbolo: string; decimales: number };
  /** Solo movimientos originales: la pantalla de detalle no ofrece "Corregir" en un ajuste.
   *  `monto` es el vigente que calcula el núcleo (`monto_vigente` del detalle), sin signo. */
  movimiento: { id: string; tipo: TipoMovimiento; monto: string; fecha: string; categoria?: string };
  onCerrar: () => void;
  onCorregido: (ajuste: AjusteDto) => void;
}

export default function DialogoCorregir({ cuenta, moneda, movimiento, onCerrar, onCorregido }: Props) {
  const [montoCorrecto, setMontoCorrecto] = useState('');
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);
  // El núcleo calcula el ajuste y el saldo resultante, igual que al corregir.
  const [vista, setVista] = useState<PrevisualizacionCorreccion | null>(null);

  const vigente = movimiento.monto.replace(/^[-+]/, '');
  const mostrar = (valor: string) => `${moneda.simbolo} ${formatearMonto(valor, moneda.decimales)}`;

  useEffect(() => {
    const monto = montoCorrecto.trim();
    let vigenteAun = true;
    const pedir = monto
      ? previsualizarCorreccion({ movimiento_id: movimiento.id, monto_correcto: monto }).catch(() => null)
      : Promise.resolve(null);
    // Un monto a medio escribir ("12,") no tiene vista previa; el error sale al enviar.
    pedir.then((resultado) => {
      if (vigenteAun) setVista(resultado);
    });
    return () => {
      vigenteAun = false;
    };
  }, [montoCorrecto, movimiento.id]);

  const efecto = vista?.diferencia ?? null;
  const sube = efecto !== null && !efecto.startsWith('-');
  const quedaNegativo = vista?.queda_negativo ?? false;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrores({});
    setEnviando(true);
    try {
      const ajuste = await corregirMovimiento({
        movimiento_id: movimiento.id,
        monto_correcto: montoCorrecto.trim(),
      });
      onCorregido(ajuste);
    } catch (err) {
      const { campo, mensaje } = aErrorCampo(err);
      // Cualquier error que no sea del monto (no existe, es un ajuste) va arriba.
      setErrores({ [campo === 'monto' ? 'monto' : 'general']: mensaje });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <Modal titulo="Corregir movimiento">
      <ErrorGeneral mensaje={errores.general} />

      <div className="bg-slate-50 border border-slate-200 rounded-xl p-3 text-sm mb-4 space-y-1">
        <div className="flex justify-between">
          <span className="text-slate-500">Monto actual del movimiento</span>
          <span className="text-slate-500">{movimiento.fecha}</span>
        </div>
        <div className="flex justify-between font-semibold text-slate-900">
          <span>
            {movimiento.tipo === 'ingreso' ? 'Ingreso' : 'Gasto'}
            {movimiento.categoria ? ` · ${movimiento.categoria}` : ''}
          </span>
          <span className={movimiento.tipo === 'ingreso' ? 'text-emerald-700' : 'text-rose-700'}>
            {movimiento.tipo === 'ingreso' ? '+' : '−'}
            {mostrar(vigente)}
          </span>
        </div>
      </div>

      <p className="text-xs text-slate-500 mb-4">
        El movimiento original no se modifica: se registra un ajuste por la diferencia y el original queda
        marcado como corregido. Escribe 0 para anularlo.
      </p>

      <form onSubmit={handleSubmit} className="space-y-4">
        <Campo etiqueta={`Monto correcto (${moneda.simbolo})`} error={errores.monto} htmlFor="corregir-monto">
          <input
            id="corregir-monto"
            type="text"
            inputMode="decimal"
            autoFocus
            value={montoCorrecto}
            onChange={(e) => setMontoCorrecto(e.target.value)}
            placeholder={vigente}
            className={claseControl(errores.monto)}
          />
        </Campo>

        {efecto !== null && (
          <p className="text-sm text-slate-700">
            Se registrará un ajuste de{' '}
            <strong className={sube ? 'text-emerald-700' : 'text-rose-700'}>
              {sube ? '+' : '−'}
              {mostrar(efecto.replace(/^-/, ''))}
            </strong>{' '}
            en el saldo.
          </p>
        )}

        {quedaNegativo && (
          <AvisoSaldoNegativo>
            Con esta corrección el saldo de <strong>{cuenta.nombre}</strong> quedará en{' '}
            <strong>{mostrar(vista!.saldo_resultante)}</strong>. Puedes corregirlo igual si es correcto.
          </AvisoSaldoNegativo>
        )}

        <Botones
          onCancelar={onCerrar}
          textoConfirmar={quedaNegativo ? 'Corregir de todos modos' : 'Corregir'}
          enviando={enviando}
          peligro={quedaNegativo}
        />
      </form>
    </Modal>
  );
}
