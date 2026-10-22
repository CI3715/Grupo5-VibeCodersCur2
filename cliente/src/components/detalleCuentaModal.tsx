'use client';

import { useState, useEffect } from 'react';
import { Cuenta, DetalleCuentaResponse, obtenerDetalleCuenta, Movimiento } from '../services/pingService';

interface Props {
  cuenta: Cuenta;
  simboloMoneda: string;
  onCerrar: () => void;
  onAbrirModalCorregir?: (movimiento: Movimiento) => void;
  onAbrirModalCrearMovimiento?: (cuenta: Cuenta) => void;
}

export default function DetalleCuentaModal({ 
  cuenta, 
  simboloMoneda, 
  onCerrar, 
  onAbrirModalCorregir,
  onAbrirModalCrearMovimiento 
}: Props) {
  const [detalle, setDetalle] = useState<DetalleCuentaResponse | null>(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Funciones de color según el tipo de cuenta
  const obtenerFondoGeneralPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-50 border-emerald-200';
      case 'banco': return 'bg-blue-50 border-blue-200';
      case 'billetera': return 'bg-amber-50 border-amber-200';
      case 'tarjeta': return 'bg-purple-50 border-purple-200';
      default: return 'bg-slate-50 border-slate-200';
    }
  };

  const obtenerColorBarraPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-500';
      case 'banco': return 'bg-blue-600';
      case 'billetera': return 'bg-amber-500';
      case 'tarjeta': return 'bg-purple-600';
      default: return 'bg-slate-500';
    }
  };

  // Estilos específicos para la caja de saldo actual según el tipo de cuenta
  const obtenerCajaSaldoPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-100/80 border-emerald-300 text-emerald-900';
      case 'banco': return 'bg-blue-100/80 border-blue-300 text-blue-900';
      case 'billetera': return 'bg-amber-100/80 border-amber-300 text-amber-900';
      case 'tarjeta': return 'bg-purple-100/80 border-purple-300 text-purple-900';
      default: return 'bg-slate-100 border-slate-300 text-slate-900';
    }
  };

  // Color del botón "+ Añadir movimiento"
  const obtenerColorBotonPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-600 hover:bg-emerald-700 shadow-emerald-600/20';
      case 'banco': return 'bg-blue-600 hover:bg-blue-700 shadow-blue-600/20';
      case 'billetera': return 'bg-amber-600 hover:bg-amber-700 shadow-amber-600/20';
      case 'tarjeta': return 'bg-purple-600 hover:bg-purple-700 shadow-purple-600/20';
      default: return 'bg-slate-800 hover:bg-slate-900 shadow-slate-800/20';
    }
  };

  const formatearMonto = (valor: string | number): string => {
    const str = String(valor ?? '').trim();
    if (!str) return '0,00';
    const esNegativo = str.startsWith('-');
    const limpio = str.replace('-', '');
    const [enteraRaw, decimalRaw = ''] = limpio.split('.');
    const enteraFormateada = enteraRaw.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
    const decimalFormateada = (decimalRaw + '00').slice(0, 2);

    return `${esNegativo ? '-' : ''}${enteraFormateada},${decimalFormateada}`;
  };

  useEffect(() => {
    async function cargar() {
      if (!cuenta.id) return;
      setCargando(true);
      setError(null);
      try {
        const res = await obtenerDetalleCuenta(cuenta.id);
        setDetalle(res);
      } catch (err) {
        setError('No se pudo cargar el detalle de la cuenta.');
      } finally {
        setCargando(false);
      }
    }
    cargar();
  }, [cuenta.id]);

  const fondoGeneralClase = obtenerFondoGeneralPorTipo(cuenta.tipo);
  const barraClase = obtenerColorBarraPorTipo(cuenta.tipo);
  const cajaSaldoClase = obtenerCajaSaldoPorTipo(cuenta.tipo);
  const botonMovimientoClase = obtenerColorBotonPorTipo(cuenta.tipo);

  return (
    <div className="fixed inset-0 bg-slate-900/50 backdrop-blur-xs flex items-center justify-center p-4 z-50">
      <div className={`border rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col shadow-2xl overflow-hidden relative ${fondoGeneralClase}`}>
        
        {/* Franja superior indicadora */}
        <div className={`h-2 w-full ${barraClase}`} />

        {/* Encabezado con la "X" roja */}
        <div className="p-6 border-b border-slate-200 flex justify-between items-center shrink-0">
          <div>
            <h2 className="text-xl font-bold text-slate-900">{cuenta.nombre}</h2>
            <p className="text-xs font-medium text-slate-600 uppercase tracking-wider mt-0.5 capitalize">
              Detalle de {cuenta.tipo === 'billetera' ? 'Billetera digital' : cuenta.tipo} · {cuenta.moneda}
            </p>
          </div>
          <button
            onClick={onCerrar}
            className="text-rose-500 hover:text-rose-700 p-2 rounded-xl hover:bg-rose-100/60 transition cursor-pointer text-lg font-bold"
          >
            ✕
          </button>
        </div>

        {cargando ? (
          <div className="p-12 text-center text-slate-400 animate-pulse">Cargando detalle...</div>
        ) : error ? (
          <div className="p-6 text-center text-rose-600">{error}</div>
        ) : detalle ? (
          <div className="p-6 overflow-y-auto space-y-6">
            
            {/* Saldo Actual */}
            <div className={`p-5 rounded-2xl border shadow-xs flex flex-col justify-center items-center text-center ${cajaSaldoClase}`}>
              <span className="text-xs font-semibold uppercase tracking-wider mb-1 opacity-80">Saldo Actual</span>
              <span className="text-3xl font-extrabold tracking-tight">
                {simboloMoneda} {formatearMonto(detalle.saldo_actual ?? cuenta.saldo)}
              </span>
            </div>

            {/* Desglose de Composición del Saldo con comprobación defensiva */}
            <div>
              <h3 className="text-xs font-bold text-slate-600 uppercase tracking-wider mb-3">Composición del Saldo</h3>
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 text-center">
                <div className="bg-white p-3 rounded-xl border border-slate-200 shadow-xs">
                  <span className="block text-[11px] text-slate-500 font-medium">Inicial</span>
                  <span className="font-bold text-slate-800 text-sm">
                    {simboloMoneda} {formatearMonto(detalle.composicion?.saldo_inicial ?? '0.00')}
                  </span>
                </div>
                <div className="bg-white p-3 rounded-xl border border-emerald-200 shadow-xs">
                  <span className="block text-[11px] text-emerald-700 font-medium">Ingresos</span>
                  <span className="font-bold text-emerald-800 text-sm">
                    +{simboloMoneda} {formatearMonto(detalle.composicion?.ingresos ?? '0.00')}
                  </span>
                </div>
                <div className="bg-white p-3 rounded-xl border border-rose-200 shadow-xs">
                  <span className="block text-[11px] text-rose-700 font-medium">Gastos</span>
                  <span className="font-bold text-rose-800 text-sm">
                    -{simboloMoneda} {formatearMonto(detalle.composicion?.gastos ?? '0.00')}
                  </span>
                </div>
                <div className="bg-white p-3 rounded-xl border border-amber-200 shadow-xs">
                  <span className="block text-[11px] text-amber-700 font-medium">Ajustes</span>
                  <span className="font-bold text-amber-800 text-sm">
                    ±{simboloMoneda} {formatearMonto(detalle.composicion?.ajustes ?? '0.00')}
                  </span>
                </div>
              </div>
            </div>

            {/* Encabezado del Historial de Movimientos + Botón "+ Añadir movimiento" */}
            <div>
              <div className="flex justify-between items-center mb-3">
                <h3 className="text-xs font-bold text-slate-600 uppercase tracking-wider">Historial de Movimientos</h3>
                
                <button
                  onClick={() => onAbrirModalCrearMovimiento?.(cuenta)}
                  className={`text-xs font-semibold text-white px-3 py-1.5 rounded-xl transition cursor-pointer shadow-xs flex items-center gap-1 ${botonMovimientoClase}`}
                >
                  <span className="text-sm font-bold leading-none">+</span> Añadir movimiento
                </button>
              </div>
              
              {(!detalle.movimientos || detalle.movimientos.length === 0) ? (
                <div className="text-center py-8 bg-white border border-dashed border-slate-300 rounded-xl text-slate-400 text-sm">
                  No hay movimientos registrados en esta cuenta.
                </div>
              ) : (
                <div className="space-y-3">
                  {detalle.movimientos.map((mov) => {
                    const esAjuste = mov.ajuste_de !== null && mov.ajuste_de !== undefined && mov.ajuste_de !== '';
                    const esGasto = (mov.monto_con_signo ?? '').startsWith('-');

                    return (
                      <div
                        key={mov.id}
                        className={`p-4 rounded-xl border transition flex items-center justify-between gap-4 shadow-xs ${
                          mov.corregido
                            ? 'bg-slate-100 border-slate-200 opacity-75'
                            : 'bg-white border-slate-200 hover:border-slate-300'
                        }`}
                      >
                        <div className="space-y-1">
                          <div className="flex items-center gap-2 flex-wrap">
                            {!esAjuste && onAbrirModalCorregir && (
                              <button
                                onClick={() => onAbrirModalCorregir(mov)}
                                title="Corregir movimiento"
                                className="p-1 rounded-lg text-slate-700 hover:text-black hover:bg-slate-100 transition cursor-pointer flex items-center justify-center"
                              >
                                <svg
                                  className="w-4 h-4"
                                  fill="none"
                                  stroke="currentColor"
                                  viewBox="0 0 24 24"
                                  xmlns="http://www.w3.org/2000/svg"
                                >
                                  <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    strokeWidth="2"
                                    d="M15.232 5.232l3.536 3.536m-2.036-5.036a2.5 2.5 0 113.536 3.536L6.5 21.036H3v-3.572L16.732 3.732z"
                                  />
                                </svg>
                              </button>
                            )}

                            <span className="font-bold text-slate-900 text-sm">{mov.categoria}</span>
                            
                            {mov.corregido && (
                              <span className="bg-slate-200 text-slate-700 text-[10px] px-2 py-0.5 rounded-full font-semibold">
                                Corregido
                              </span>
                            )}
                            {esAjuste && (
                              <span className="bg-amber-200 text-amber-800 text-[10px] px-2 py-0.5 rounded-full font-semibold">
                                Ajuste
                              </span>
                            )}
                          </div>
                          
                          {mov.nota && <p className="text-xs text-slate-500">{mov.nota}</p>}
                          <span className="text-[11px] text-slate-400 block">{mov.fecha}</span>
                        </div>

                        <div className="text-right shrink-0 flex flex-col items-end gap-1">
                          <span
                            className={`font-bold text-base ${
                              mov.corregido
                                ? 'line-through text-slate-400'
                                : esGasto
                                ? 'text-rose-600'
                                : 'text-emerald-600'
                            }`}
                          >
                            {simboloMoneda} {formatearMonto((mov.monto_con_signo ?? '').replace('+', ''))}
                          </span>
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

          </div>
        ) : null}

      </div>
    </div>
  );
}
