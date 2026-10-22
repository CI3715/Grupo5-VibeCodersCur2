'use client';

import { useMemo, useState } from 'react';
import {
  aErrorCampo,
  corregirMovimiento,
  type MovimientoDto,
  type TipoMovimiento,
} from '../services/movimientosService';
import { aUnidades, deUnidades, formatearMonto } from '../utils/montos';
import { AvisoSaldoNegativo, Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  cuenta: { id: string; nombre: string; saldo: string };
  moneda: { simbolo: string; decimales: number };
  /** Solo movimientos originales: la pantalla de detalle no ofrece "Corregir" en un ajuste. */
  movimiento: { id: string; tipo: TipoMovimiento; monto: string; fecha: string; categoria?: string };
  onCerrar: () => void;
  onCorregido: (ajuste: MovimientoDto) => void;
}

export default function DialogoCorregir({ cuenta, moneda, movimiento, onCerrar, onCorregido }: Props) {
  const [montoCorrecto, setMontoCorrecto] = useState('');
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);

  // El monto puede venir con signo desde la lista ("-500.00"); se usa su valor absoluto.
  const original = aUnidades(movimiento.monto.replace(/^[-+]/, ''), moneda.decimales) ?? BigInt(0);
  const mostrar = (unidades: bigint) =>
    `${moneda.simbolo} ${formatearMonto(deUnidades(unidades, moneda.decimales), moneda.decimales)}`;

  // El ajuste es la diferencia (correcto − original) con el mismo tipo del
  // original; en el saldo, un gasto la resta y un ingreso la suma.
  const diferencia = useMemo(() => {
    const correcto = aUnidades(montoCorrecto, moneda.decimales);
    if (correcto === null || correcto <= BigInt(0)) return null;
    return correcto - original;
  }, [montoCorrecto, moneda.decimales, original]);

  const efectoEnSaldo = diferencia === null ? null : movimiento.tipo === 'gasto' ? -diferencia : diferencia;
  const saldo = aUnidades(cuenta.saldo, moneda.decimales);
  const saldoResultante = efectoEnSaldo !== null && saldo !== null ? saldo + efectoEnSaldo : null;
  const quedaNegativo = saldoResultante !== null && saldoResultante < BigInt(0) && efectoEnSaldo! < BigInt(0);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (diferencia === BigInt(0)) {
      setErrores({ monto: 'El monto correcto es igual al original; no hay nada que corregir.' });
      return;
    }
    setErrores({});
    setEnviando(true);
    try {
      const ajuste = await corregirMovimiento({
        cuenta_id: cuenta.id,
        movimiento_id: movimiento.id,
        monto_correcto: montoCorrecto.trim(),
      });
      onCorregido(ajuste);
    } catch (err) {
      const { campo, mensaje } = aErrorCampo(err);
      // El dominio reporta el monto con campo "monto"; cualquier otro
      // (movimiento ya corregido, es un ajuste, no existe) va arriba.
      setErrores({ [campo === 'monto' || campo === 'monto_correcto' ? 'monto' : 'general']: mensaje });
    } finally {
      setEnviando(false);
    }
  };

  return (
    <Modal titulo="Corregir movimiento">
      <ErrorGeneral mensaje={errores.general} />

      <div className="bg-slate-50 border border-slate-200 rounded-xl p-3 text-sm mb-4 space-y-1">
        <div className="flex justify-between">
          <span className="text-slate-500">Movimiento original</span>
          <span className="text-slate-500">{movimiento.fecha}</span>
        </div>
        <div className="flex justify-between font-semibold text-slate-900">
          <span>
            {movimiento.tipo === 'ingreso' ? 'Ingreso' : 'Gasto'}
            {movimiento.categoria ? ` · ${movimiento.categoria}` : ''}
          </span>
          <span className={movimiento.tipo === 'ingreso' ? 'text-emerald-700' : 'text-rose-700'}>
            {movimiento.tipo === 'ingreso' ? '+' : '−'}
            {mostrar(original)}
          </span>
        </div>
      </div>

      <p className="text-xs text-slate-500 mb-4">
        El movimiento original no se modifica: se registra un ajuste por la diferencia y el original queda
        marcado como corregido.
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
            placeholder={deUnidades(original, moneda.decimales)}
            className={claseControl(errores.monto)}
          />
        </Campo>

        {diferencia !== null && diferencia !== BigInt(0) && (
          <p className="text-sm text-slate-700">
            Se registrará un ajuste de{' '}
            <strong>
              {diferencia > BigInt(0) ? '+' : '−'}
              {mostrar(diferencia > BigInt(0) ? diferencia : -diferencia)}
            </strong>{' '}
            sobre el {movimiento.tipo}.
          </p>
        )}

        {quedaNegativo && (
          <AvisoSaldoNegativo>
            Con esta corrección el saldo de <strong>{cuenta.nombre}</strong> quedará en{' '}
            <strong>{mostrar(saldoResultante!)}</strong>. Puedes corregirlo igual si es correcto.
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
