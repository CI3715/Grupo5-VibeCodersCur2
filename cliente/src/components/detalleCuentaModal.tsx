'use client';

import { useState, useEffect } from 'react';
import { Cuenta } from '../services/pingService';
import {
  DetalleCuenta,
  MovimientoDetalle,
  TipoMovimiento,
  obtenerDetalleCuenta,
} from '../services/movimientosService';
import { formatearMonto } from '../utils/montos';

/** Movimiento original listo para el diálogo "Corregir": `monto` es el vigente, sin signo. */
export interface MovimientoACorregir {
  id: string;
  tipo: TipoMovimiento;
  monto: string;
  fecha: string;
  categoria: string;
}

interface Props {
  cuenta: Cuenta;
  moneda: { simbolo: string; decimales: number };
  onCerrar: () => void;
  onAbrirModalCorregir?: (movimiento: MovimientoACorregir) => void;
  onAbrirModalCrearMovimiento?: (cuenta: Cuenta) => void;
}

export default function DetalleCuentaModal({
  cuenta,
  moneda,
  onCerrar,
  onAbrirModalCorregir,
  onAbrirModalCrearMovimiento,
}: Props) {
  const [detalle, setDetalle] = useState<DetalleCuenta | null>(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Funciones de color según el tipo de cuenta
  /*const obtenerFondoGeneralPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-50 border-emerald-200';
      case 'banco': return 'bg-blue-50 border-blue-200';
      case 'billetera': return 'bg-amber-50 border-amber-200';
      case 'tarjeta': return 'bg-purple-50 border-purple-200';
      default: return 'bg-slate-50 border-slate-200';
    }
  };*/

  const obtenerColorBarraPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-500';
      case 'banco': return 'bg-blue-800';
      case 'billetera': return 'bg-amber-500';
      case 'tarjeta': return 'bg-purple-600';
      default: return 'bg-slate-500';
    }
  };

  const obtenerCajaSaldoPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-100/80 border-emerald-300 text-emerald-900';
      case 'banco': return 'bg-blue-100/80 border-blue-300 text-blue-900';
      case 'billetera': return 'bg-amber-100/80 border-amber-300 text-amber-900';
      case 'tarjeta': return 'bg-purple-100/80 border-purple-300 text-purple-900';
      default: return 'bg-slate-100 border-slate-300 text-slate-900';
    }
  };
{/*
  const obtenerColorBotonPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-600 hover:bg-emerald-700 shadow-emerald-600/20';
      case 'banco': return 'bg-blue-600 hover:bg-blue-700 shadow-blue-600/20';
      case 'billetera': return 'bg-amber-600 hover:bg-amber-700 shadow-amber-600/20';
      case 'tarjeta': return 'bg-purple-600 hover:bg-purple-700 shadow-purple-600/20';
      default: return 'bg-slate-800 hover:bg-slate-900 shadow-slate-800/20';
    }
  };*/}

  /** Monto sin signo: "$ 1.750,00" (el saldo puede ser negativo: "$ -10,00"). */
  const mostrar = (valor: string) => `${moneda.simbolo} ${formatearMonto(valor, moneda.decimales)}`;

  /** Monto con su signo delante: "+$ 800,00" o "−$ 500,00". */
  const mostrarConSigno = (valor: string) => {
    const negativo = valor.trim().startsWith('-');
    const absoluto = valor.trim().replace(/^[-+]/, '');
    return `${negativo ? '−' : '+'}${moneda.simbolo} ${formatearMonto(absoluto, moneda.decimales)}`;
  };

  useEffect(() => {
    if (!cuenta.id) return;
    let vigente = true;
    obtenerDetalleCuenta(cuenta.id)
      .then((res) => vigente && setDetalle(res))
      .catch(() => vigente && setError('No se pudo cargar el detalle de la cuenta.'))
      .finally(() => vigente && setCargando(false));
    return () => {
      vigente = false;
    };
  }, [cuenta.id]);

  {/*const fondoGeneralClase = obtenerFondoGeneralPorTipo(cuenta.tipo);*/}
  const barraClase = obtenerColorBarraPorTipo(cuenta.tipo);
  const cajaSaldoClase = obtenerCajaSaldoPorTipo(cuenta.tipo);
  //const botonMovimientoClase = obtenerColorBotonPorTipo(cuenta.tipo);

  const movimientos = detalle?.movimientos ?? [];
  const buscar = (id: string | null) => movimientos.find((m) => m.id === id);
  const ajustesDe = (original: MovimientoDetalle) =>
    movimientos.filter((m) => m.es_ajuste && m.movimiento_original_id === original.id);

  const corregir = (mov: MovimientoDetalle) => {
     if (
        mov.tipo === 'ajuste' ||
        mov.es_gasto_grupo ||
        mov.origen === 'gasto_grupo' ||
        String(mov.tipo) === 'gasto_grupo'
     ) {
        return;
  }
  onAbrirModalCorregir?.({
    id: mov.id,
    tipo: mov.tipo,
    monto: mov.monto_vigente ?? mov.monto.replace(/^[-+]/, ''),
    fecha: mov.fecha,
    categoria: mov.categoria,
  });
};

  return (
    <div className="fixed inset-0 bg-slate-900/50 backdrop-blur-xs flex items-center justify-center p-4 z-50">
      {/*<div className={`border rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col shadow-2xl overflow-hidden relative ${fondoGeneralClase}`}>*/}
      <div className="bg-white border border-slate-200 rounded-2xl max-w-2xl w-full max-h-[90vh] flex flex-col shadow-2xl overflow-hidden relative">

        {/* Franja superior indicadora */}
        <div className={`h-2 w-full ${barraClase}`} />

        {/* Encabezado */}
        <div className="p-6 border-b border-slate-200 flex justify-between items-center shrink-0">
          <div>
            <h2 className="text-xl font-bold text-slate-900">{cuenta.nombre}</h2>
            <p className="text-xs font-medium text-slate-600 uppercase tracking-wider mt-0.5 capitalize">
              Detalle de {cuenta.tipo === 'billetera' ? 'Billetera digital' : cuenta.tipo} · {cuenta.moneda}
            </p>
          </div>
          <button
            onClick={onCerrar}
            aria-label="Cerrar detalle"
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

            {/* Saldo Actual 
            <div className={`p-5 rounded-2xl border shadow-xs flex flex-col justify-center items-center text-center ${cajaSaldoClase}`}>
              <span className="text-xs font-semibold uppercase tracking-wider mb-1 opacity-80">Saldo Actual</span>
              <span className="text-3xl font-extrabold tracking-tight">{mostrar(detalle.saldo_actual)}</span>
            </div>*/}
            
            <div className="bg-white p-5 rounded-2xl border border-slate-200 shadow-xs flex flex-col justify-center items-center text-center text-slate-900">
              <span className="text-xs font-semibold text-slate-500 uppercase tracking-wider mb-1">Saldo Actual</span>
              <span className="text-3xl font-extrabold tracking-tight">{mostrar(detalle.saldo_actual)}</span>
            </div>

            {/* Desglose de Composición del Saldo: inicial + ingresos − gastos ± ajustes */}
            <div>
              <h3 className="text-xs font-bold text-slate-600 uppercase tracking-wider mb-3">Composición del Saldo</h3>
              <div className="grid grid-cols-2 md:grid-cols-4 gap-3 text-center">
                <div className="bg-white p-3 rounded-xl border border-slate-200 shadow-xs">
                  <span className="block text-[11px] text-slate-500 font-medium">Inicial</span>
                  <span className="font-bold text-slate-800 text-sm">{mostrar(detalle.saldo_inicial)}</span>
                </div>
                <div className="bg-white p-3 rounded-xl border border-emerald-200 shadow-xs">
                  <span className="block text-[11px] text-emerald-700 font-medium">Ingresos</span>
                  <span className="font-bold text-emerald-800 text-sm">{mostrarConSigno(detalle.total_ingresos)}</span>
                </div>
                <div className="bg-white p-3 rounded-xl border border-rose-200 shadow-xs">
                  <span className="block text-[11px] text-rose-700 font-medium">Gastos</span>
                  <span className="font-bold text-rose-800 text-sm">{mostrarConSigno(`-${detalle.total_gastos}`)}</span>
                </div>
                <div className="bg-white p-3 rounded-xl border border-amber-200 shadow-xs">
                  <span className="block text-[11px] text-amber-700 font-medium">Ajustes</span>
                  <span className="font-bold text-amber-800 text-sm">{mostrarConSigno(detalle.total_ajustes)}</span>
                </div>
              </div>
            </div>

            {/* Historial de Movimientos */}
            <div>
              <div className="flex justify-between items-center mb-3">
                <h3 className="text-xs font-bold text-slate-600 uppercase tracking-wider">Historial de Movimientos</h3>

                <button
                  onClick={() => onAbrirModalCrearMovimiento?.(cuenta)}
                  className={`shrink-0 bg-blue-600 hover:bg-blue-500 text-white text-sm font-medium px-3 py-1.5 rounded-xl transition shadow-sm shadow-blue-500/20 cursor-pointer flex items-center gap-1`}
                >
                  <span className="text-sm font-bold leading-none">+</span> Añadir movimiento
                </button>
              </div>

              {movimientos.length === 0 ? (
                <div className="text-center py-8 bg-white border border-dashed border-slate-300 rounded-xl text-slate-400 text-sm">
                  No hay movimientos registrados en esta cuenta.
                </div>
              ) : (
                <div className="space-y-3">
                  {movimientos.map((mov) => {
                    const esGasto = mov.monto.trim().startsWith('-');
                    const esGastoGrupo = Boolean(
    			mov.es_gasto_grupo ||
    			mov.origen === 'gasto_grupo' ||
    			String(mov.tipo) === 'gasto_grupo' ||
    			mov.nota?.startsWith('Grupo ·') ||
    			mov.categoria?.startsWith('Grupo ·')
  		    );
                    const original = mov.es_ajuste ? buscar(mov.movimiento_original_id) : undefined;
                    const ajustes = mov.corregido ? ajustesDe(mov) : [];

                    return (
                      <div
                        key={mov.id}
                        className={`p-4 rounded-xl border transition flex items-center justify-between gap-4 shadow-xs ${
                          mov.es_ajuste
                            ? 'bg-amber-50/60 border-amber-200 ml-6'
                            : mov.corregido
                            ? 'bg-slate-100 border-slate-200'
                            : 'bg-white border-slate-200 hover:border-slate-300'
                        }`}
                      >
                        <div className="space-y-1 min-w-0">
                          <div className="flex items-center gap-2 flex-wrap">
                            <span className="font-bold text-slate-900 text-sm">{mov.categoria}</span>
                            
                            {esGastoGrupo && (
   			       <span className="bg-indigo-100 text-indigo-800 text-[10px] px-2 py-0.5 rounded-full font-semibold">
      				  Gasto de grupo
    			       </span>
  			    )}

                            {mov.corregido && (
                              <span className="bg-slate-200 text-slate-700 text-[10px] px-2 py-0.5 rounded-full font-semibold">
                                Corregido
                              </span>
                            )}
                            {mov.es_ajuste && (
                              <span className="bg-amber-200 text-amber-800 text-[10px] px-2 py-0.5 rounded-full font-semibold">
                                Ajuste
                              </span>
                            )}
                          </div>

                          {mov.nota && <p className="text-xs text-slate-500">{mov.nota}</p>}

                          {/* Relación entre el ajuste y su movimiento original */}
                          {mov.es_ajuste && (
                            <p className="text-xs text-amber-800">
                              ↳ Corrige el {original ? original.tipo : 'movimiento'}
                              {original ? ` de ${original.categoria} del ${original.fecha} (${mostrarConSigno(original.monto)})` : ''}
                            </p>
                          )}
                          {mov.corregido && ajustes.length > 0 && (
                            <p className="text-xs text-slate-600">
                              Corregido con {ajustes.length === 1 ? '1 ajuste' : `${ajustes.length} ajustes`} · monto
                              vigente {mostrar(mov.monto_vigente ?? mov.monto.replace(/^[-+]/, ''))}
                            </p>
                          )}

                          <span className="text-[11px] text-slate-400 block">{mov.fecha}</span>
                        </div>

                        <div className="text-right shrink-0 flex flex-col items-end gap-2">
                          <span className={`font-bold text-base ${esGasto ? 'text-rose-600' : 'text-emerald-600'}`}>
                            {mostrarConSigno(mov.monto)}
                          </span>

                          {/* Solo los movimientos originales se corrigen; nunca se editan ni se eliminan. */}
                          {!mov.es_ajuste && !esGastoGrupo && onAbrirModalCorregir && (
                            <button
                              onClick={() => corregir(mov)}
                              className="text-xs font-semibold text-slate-700 bg-white border border-slate-300 hover:bg-slate-50 px-2.5 py-1 rounded-lg transition cursor-pointer"
                            >
                              Corregir
                            </button>
                          )}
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
