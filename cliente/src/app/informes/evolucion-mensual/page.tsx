'use client';

import { useState, useEffect, useMemo } from 'react';
import {
  ResponsiveContainer,
  ComposedChart,
  Bar,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
} from 'recharts';

import MenuNavegacion from '../../../components/MenuNavegacion';
import {
  informeEvolucionMensual,
  type MesEvolucion,
} from '../../../services/informesService';
import {
  obtenerMonedaBase,
  cambiarMonedaBase,
  listarMonedas,
  type MonedaCatalogo,
} from '../../../services/cambioService';
import { obtenerCuentas, type Cuenta } from '../../../services/pingService';
import { fechaDeHoy, formatearMonto } from '../../../utils/montos';

function formatearFechaCorta(fechaIso: string): string {
  const partes = fechaIso.split('-');
  if (partes.length !== 3) return fechaIso;
  return `${partes[2]}/${partes[1]}/${partes[0]}`;
}

function fechaHaceDoceMeses(hoy: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(hoy);
  if (!match) return '2025-01-01';
  let anio = parseInt(match[1], 10);
  let mes = parseInt(match[2], 10) - 11;
  while (mes <= 0) {
    mes += 12;
    anio -= 1;
  }
  const mesStr = String(mes).padStart(2, '0');
  return `${anio}-${mesStr}-01`;
}

export default function PantallaEvolucionMensual() {
  const hoyStr = fechaDeHoy();
  const inicioDoceMeses = fechaHaceDoceMeses(hoyStr);

  const [desde, setDesde] = useState(inicioDoceMeses);
  const [hasta, setHasta] = useState(hoyStr);
  const [cuentaId, setCuentaId] = useState<string>('');

  const [monedaBase, setMonedaBase] = useState('USD');
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [informe, setInforme] = useState<MesEvolucion[] | null>(null);

  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    async function init() {
      try {
        const [listaMonedas, baseActual, respCuentas] = await Promise.all([
          listarMonedas(),
          obtenerMonedaBase(),
          obtenerCuentas(),
        ]);
        setMonedas(Array.isArray(listaMonedas) ? listaMonedas : []);
        setMonedaBase(baseActual);
        setCuentas(Array.isArray(respCuentas?.cuentas) ? respCuentas.cuentas : []);
      } catch (e) {
        console.error(e);
      }
    }
    init();
  }, []);

  useEffect(() => {
    if (!desde || !hasta) return;
    let activo = true;

    informeEvolucionMensual({
      desde,
      hasta,
      cuenta_id: cuentaId || null,
    })
      .then((lista) => {
        if (!activo) return;
        setError(null);
        setInforme(Array.isArray(lista) ? lista : []);
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const msg =
          typeof err === 'string'
            ? err
            : err && typeof err === 'object' && 'mensaje' in err
              ? String((err as { mensaje: string }).mensaje)
              : err instanceof Error
                ? err.message
                : 'No se pudo cargar la evolución mensual.';
        setError(msg);
        setInforme(null);
      })
      .finally(() => {
        if (activo) setCargando(false);
      });

    return () => {
      activo = false;
    };
  }, [desde, hasta, cuentaId, monedaBase]);

  const handleCambiarBase = async (nuevaBase: string) => {
    try {
      await cambiarMonedaBase(nuevaBase);
      if (desde && hasta) setCargando(true);
      setMonedaBase(nuevaBase);
    } catch {
      setError('No se pudo cambiar la moneda base.');
    }
  };

  const baseActiva = monedaBase;

  const decimalesBase = useMemo(() => {
    const m = monedas.find((mon) => mon.codigo === baseActiva);
    return m ? m.decimales : 2;
  }, [monedas, baseActiva]);

  const simboloBase = useMemo(() => {
    const m = monedas.find((mon) => mon.codigo === baseActiva);
    return m ? m.simbolo : baseActiva;
  }, [monedas, baseActiva]);

  const formatearConDecimales = (valor: string | undefined) => {
    return formatearMonto(valor ?? '0', decimalesBase);
  };

  const datosBarras = useMemo(() => {
    if (!informe) return [];
    return informe.map((m) => ({
      mes: m.mes,
      ingresosVisual: m.faltante ? null : (m.ingresos ?? null),
      gastosVisual: m.faltante ? null : (m.gastos ?? null),
      netoVisual: m.faltante ? null : (m.neto ?? null),
    }));
  }, [informe]);

  const sinDatos =
    !cargando &&
    !error &&
    informe !== null &&
    informe.length === 0;

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 px-3 py-5 sm:px-6 md:p-10 flex flex-col items-center">
      <div className="max-w-3xl w-full flex flex-col space-y-4 pb-6">
        {/* Encabezado */}
        <div className="flex justify-between items-center gap-2">
          <div className="flex items-center gap-2.5 sm:gap-3">
            <MenuNavegacion />
            <h1 className="text-2xl sm:text-3xl font-bold tracking-tight text-slate-900">
              Evolución mensual
            </h1>
          </div>
        </div>

        {/* Filtros */}
        <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Moneda Base</label>
            <select
              value={monedaBase}
              onChange={(e) => handleCambiarBase(e.target.value)}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-semibold text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            >
              {monedas.map((m) => (
                <option key={m.codigo} value={m.codigo}>
                  {m.codigo} - {m.nombre}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Desde</label>
            <input
              type="date"
              value={desde}
              max={hasta}
              onChange={(e) => {
                if (e.target.value && hasta) setCargando(true);
                setDesde(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Hasta</label>
            <input
              type="date"
              value={hasta}
              onChange={(e) => {
                if (desde && e.target.value) setCargando(true);
                setHasta(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Cuenta</label>
            <select
              value={cuentaId}
              onChange={(e) => {
                if (desde && hasta) setCargando(true);
                setCuentaId(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            >
              <option value="">Todas las cuentas</option>
              {cuentas.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nombre} ({c.moneda})
                </option>
              ))}
            </select>
          </div>
        </div>

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm text-center">
            {error}
          </div>
        )}

        {cargando ? (
          <div className="py-10 text-center text-slate-400 animate-pulse text-base">
            Cargando evolución mensual...
          </div>
        ) : sinDatos ? (
          <div className="bg-white rounded-2xl p-8 shadow-sm border border-slate-200 text-center text-sm font-medium text-slate-500">
            sin datos
          </div>
        ) : informe ? (
          <div className="bg-white rounded-2xl p-4 sm:p-5 shadow-sm border border-slate-200 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Ingresos, Gastos y Neto Mensual en {baseActiva}
              </h2>
              <div className="flex flex-wrap items-center gap-4 text-xs font-medium text-slate-600">
                <span className="flex items-center gap-1.5">
                  <span className="inline-block w-3 h-3 rounded-sm bg-blue-600" />
                  Ingresos
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="inline-block w-3 h-3 rounded-sm bg-slate-400" />
                  Gastos
                </span>
                <span className="flex items-center gap-1.5">
                  <span className="inline-block w-3 h-0.5 bg-blue-800" />
                  Neto
                </span>
              </div>
            </div>

            {/* Gráfica de barras agrupadas + línea del neto mensual */}
            <div className="h-64 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <ComposedChart
                  data={datosBarras}
                  margin={{ top: 10, right: 8, left: 0, bottom: 8 }}
                >
                  <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
                  <XAxis dataKey="mes" tick={{ fontSize: 11 }} />
                  <YAxis tick={{ fontSize: 11 }} width={52} />
                  <Bar
                    dataKey="ingresosVisual"
                    name="Ingresos"
                    fill="#2563eb"
                    radius={[6, 6, 0, 0]}
                  />
                  <Bar
                    dataKey="gastosVisual"
                    name="Gastos"
                    fill="#94a3b8"
                    radius={[6, 6, 0, 0]}
                  />
                  <Line
                    type="monotone"
                    dataKey="netoVisual"
                    name="Neto"
                    stroke="#1e40af"
                    strokeWidth={2.5}
                    connectNulls={false}
                    dot={{ r: 4, fill: '#1e40af' }}
                    activeDot={{ r: 6 }}
                  />
                </ComposedChart>
              </ResponsiveContainer>
            </div>

            {/* Tabla mensual con Ingresos, Gastos y Resultado Neto en cuadro deslizante */}
            <div className="overflow-x-auto overflow-y-auto max-h-[420px] border-t border-slate-100 pt-3">
              <table className="w-full text-left border-collapse text-xs sm:text-sm">
                <thead>
                  <tr className="border-b border-slate-200 text-slate-500">
                    <th className="py-2 pr-2 font-semibold">Mes</th>
                    <th className="py-2 px-2 font-semibold text-right">Ingresos</th>
                    <th className="py-2 px-2 font-semibold text-right">Gastos</th>
                    <th className="py-2 pl-2 font-semibold text-right">Neto</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {informe.map((fila) => (
                    <tr key={fila.mes}>
                      <td className="py-2.5 pr-2 font-medium text-slate-900 whitespace-nowrap">
                        {fila.mes}
                      </td>
                      {fila.faltante ||
                      fila.ingresos === undefined ||
                      fila.gastos === undefined ||
                      fila.neto === undefined ? (
                        <td colSpan={3} className="py-2.5 pl-2 text-right whitespace-nowrap">
                          <span className="inline-block bg-amber-100 text-amber-900 font-sans text-xs px-2 py-0.5 rounded-lg">
                            {fila.faltante
                              ? `Falta tasa ${fila.faltante.origen} → ${fila.faltante.destino} (hasta ${formatearFechaCorta(
                                  fila.faltante.hasta_fecha
                                )})`
                              : 'Falta tasa para calcular el mes'}
                          </span>
                        </td>
                      ) : (
                        <>
                          <td className="py-2.5 px-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {simboloBase} {formatearConDecimales(fila.ingresos)}
                          </td>
                          <td className="py-2.5 px-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {simboloBase} {formatearConDecimales(fila.gastos)}
                          </td>
                          <td className="py-2.5 pl-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {simboloBase} {formatearConDecimales(fila.neto)}
                          </td>
                        </>
                      )}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        ) : null}
      </div>
    </main>
  );
}
