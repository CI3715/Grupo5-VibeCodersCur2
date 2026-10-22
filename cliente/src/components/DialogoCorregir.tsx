'use client';

import { useMemo, useState } from 'react';
import {
  aErrorCampo,
  corregirMovimiento,
  type AjusteDto,
  type TipoMovimiento,
} from '../services/movimientosService';
import { aUnidades, deUnidades, formatearMonto } from '../utils/montos';
import { AvisoSaldoNegativo, Botones, Campo, ErrorGeneral, Modal, claseControl } from './formulario';

interface Props {
  cuenta: { nombre: string; saldo: string };
  moneda: { simbolo: string; decimales: number };
  /** Solo movimientos originales: la pantalla de detalle no ofrece "Corregir" en un ajuste.
   *  `monto` es el vigente (original + correcciones anteriores, ver `montoVigente`), sin signo. */
  movimiento: { id: string; tipo: TipoMovimiento; monto: string; fecha: string; categoria?: string };
  onCerrar: () => void;
  onCorregido: (ajuste: AjusteDto) => void;
}

export default function DialogoCorregir({ cuenta, moneda, movimiento, onCerrar, onCorregido }: Props) {
  const [montoCorrecto, setMontoCorrecto] = useState('');
  const [errores, setErrores] = useState<Record<string, string>>({});
  const [enviando, setEnviando] = useState(false);

  const vigente = aUnidades(movimiento.monto.replace(/^[-+]/, ''), moneda.decimales) ?? BigInt(0);
  const mostrar = (unidades: bigint) =>
    `${moneda.simbolo} ${formatearMonto(deUnidades(unidades, moneda.decimales), moneda.decimales)}`;

  // Cuánto cambia el movimiento (correcto − vigente). Un 0 como monto
  // correcto es válido: anula el movimiento por completo.
  const cambio = useMemo(() => {
    const correcto = aUnidades(montoCorrecto, moneda.decimales);
    if (correcto === null || correcto < BigInt(0)) return null;
    return correcto - vigente;
  }, [montoCorrecto, moneda.decimales, vigente]);

  // Efecto del ajuste en el saldo: un gasto mayor lo baja, un ingreso mayor lo sube.
  const efectoEnSaldo = cambio === null ? null : movimiento.tipo === 'gasto' ? -cambio : cambio;
  const saldo = aUnidades(cuenta.saldo, moneda.decimales);
  const saldoResultante = efectoEnSaldo !== null && saldo !== null ? saldo + efectoEnSaldo : null;
  const quedaNegativo =
    saldoResultante !== null && saldoResultante < BigInt(0) && efectoEnSaldo! < BigInt(0);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (cambio === BigInt(0)) {
      setErrores({ monto: 'El monto corregido es igual al actual.' });
      return;
    }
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
            placeholder={deUnidades(vigente, moneda.decimales)}
            className={claseControl(errores.monto)}
          />
        </Campo>

        {efectoEnSaldo !== null && efectoEnSaldo !== BigInt(0) && (
          <p className="text-sm text-slate-700">
            Se registrará un ajuste de{' '}
            <strong className={efectoEnSaldo > BigInt(0) ? 'text-emerald-700' : 'text-rose-700'}>
              {efectoEnSaldo > BigInt(0) ? '+' : '−'}
              {mostrar(efectoEnSaldo > BigInt(0) ? efectoEnSaldo : -efectoEnSaldo)}
            </strong>{' '}
            en el saldo.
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
