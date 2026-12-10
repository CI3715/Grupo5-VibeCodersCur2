'use client';

import { useState, useEffect, useMemo } from 'react';
import Link from 'next/link';
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  LineChart,
  Line,
  XAxis,
  YAxis,
  CartesianGrid,
  ReferenceDot,
} from 'recharts';

import MenuNavegacion from '../../../components/MenuNavegacion';

import {
  consultarPatrimonio,
  RespuestaPatrimonio,
  obtenerCuentas,
  type Cuenta,
} from '../../../services/pingService';

import {
  obtenerMonedaBase,
  cambiarMonedaBase,
  listarMonedas,
  MonedaCatalogo,
} from '../../../services/cambioService';

import {
  informePatrimonio,
  type InformePatrimonio,
  type Faltante,
} from '../../../services/informesService';

import { fechaDeHoy, formatearMonto } from '../../../utils/montos';


function formatearFechaCorta(fechaIso: string): string {
  const partes = fechaIso.split('-');
  if (partes.length !== 3) return fechaIso;
  return `${partes[2]}/${partes[1]}/${partes[0]}`;
}

export default function PantallaPatrimonio() {
  const hoyStr = fechaDeHoy();

  // Estado consulta puntual
  const [fechaConsulta, setFechaConsulta] = useState(hoyStr);
  const [monedaBase, setMonedaBase] = useState('USD');
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [datosPatrimonio, setDatosPatrimonio] = useState<RespuestaPatrimonio | null>(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Estado informe (rango, cuenta y gráficas)
  const [desde, setDesde] = useState('2026-01-01');
  const [hasta, setHasta] = useState(hoyStr);
  const [cuentaId, setCuentaId] = useState<string>('');
  const [modoComposicion, setModoComposicion] = useState<'cuenta' | 'moneda'>('cuenta');
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [informe, setInforme] = useState<InformePatrimonio | null>(null);
  const [cargandoInforme, setCargandoInforme] = useState(true);
  const [errorInforme, setErrorInforme] = useState<string | null>(null);

  useEffect(() => {
    async function init() {
      try {
        const [listaMonedas, baseActual, resCuentas] = await Promise.all([
          listarMonedas(),
          obtenerMonedaBase(),
          obtenerCuentas(),
        ]);
        setMonedas(listaMonedas);
        setMonedaBase(baseActual);
        setCuentas(resCuentas.cuentas ?? []);
      } catch (e) {
        console.error(e);
      }
    }
    init();
  }, []);

  const cargarPatrimonio = async (fecha: string) => {
    setCargando(true);
    setError(null);
    try {
      const resultado = await consultarPatrimonio(fecha);
      setDatosPatrimonio(resultado);
    } catch (err: unknown) {
      setError(typeof err === 'string' ? err : 'Error al consultar el patrimonio histórico.');
    } finally {
      setCargando(false);
    }
  };

  useEffect(() => {
    let activo = true;

    consultarPatrimonio(fechaConsulta)
      .then((resultado) => {
        if (!activo) return;
        setError(null);
        setDatosPatrimonio(resultado);
      })
      .catch((err: unknown) => {
        if (!activo) return;
        setError(typeof err === 'string' ? err : 'Error al consultar el patrimonio histórico.');
      })
      .finally(() => {
        if (activo) setCargando(false);
      });

    return () => {
      activo = false;
    };
  }, [fechaConsulta]);

  useEffect(() => {
    let activo = true;

    informePatrimonio({
      desde,
      hasta,
      cuenta_id: cuentaId || null,
    })
      .then((resultado) => {
        if (!activo) return;
        setErrorInforme(null);
        setInforme(resultado);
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
                : 'Error al consultar el informe de evolución de patrimonio.';
        setErrorInforme(msg);
      })
      .finally(() => {
        if (activo) setCargandoInforme(false);
      });

    return () => {
      activo = false;
    };
  }, [desde, hasta, cuentaId, monedaBase]);

  const handleCambiarBase = async (nuevaBase: string) => {
    try {
      await cambiarMonedaBase(nuevaBase);
      setCargandoInforme(true);
      setMonedaBase(nuevaBase);
      await cargarPatrimonio(fechaConsulta);
    } catch {
      setError('No se pudo cambiar la moneda base.');
    }
  };

  const decimalesDeMoneda = (codigoMoneda: string): number => {
    const monedaObj = monedas.find((m) => m.codigo === codigoMoneda);
    return monedaObj ? monedaObj.decimales : 2;
  };

  const formatearConDecimalesMoneda = (valor: string | undefined, codigoMoneda: string) => {
    return formatearMonto(valor ?? '0', decimalesDeMoneda(codigoMoneda));
  };

  const simboloMoneda = (codigo: string) => {
    const m = monedas.find((mon) => mon.codigo === codigo);
    return m ? m.simbolo : codigo;
  };

  const sinDatosInforme =
    !cargandoInforme &&
    !errorInforme &&
    informe !== null &&
    informe.composicion.length === 0 &&
    informe.evolucion.length === 0;

  const baseActiva = informe?.moneda_base || monedaBase;

  const datosBarras = useMemo(() => {
    if (!informe) return [];

    // Sin tasa no hay valor en la moneda base: la barra no se dibuja (nunca
    // en 0, que sería un valor incorrecto) y abajo se dice qué falta.
    if (modoComposicion === 'moneda') {
      return (informe.composicion_moneda ?? []).map((item) => ({
        etiqueta: item.moneda,
        valorBase: item.valor_base ?? null,
      }));
    }

    return informe.composicion.map((item) => ({
      etiqueta: item.cuenta,
      valorBase: item.valor_base ?? null,
    }));
  }, [informe, modoComposicion]);

  const barrasSinTasa = datosBarras
    .filter((barra) => barra.valorBase === null)
    .map((barra) => barra.etiqueta);

  const datosLinea = useMemo(() => {
    if (!informe) return [];
    return informe.evolucion.map((punto) => ({
      mes: punto.mes,
      total: punto.total ?? null,
      faltante: punto.faltante,
    }));
  }, [informe]);

  const faltantesMes = useMemo(() => {
    if (!informe) return [];
    return informe.evolucion
      .filter((p): p is { mes: string; faltante: Faltante } => Boolean(p.faltante))
      .map((p) => ({ mes: p.mes, ...p.faltante }));
  }, [informe]);

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 px-3 py-5 sm:px-6 md:p-10 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-5">
        {/* Encabezado + Menú compartido */}
        <div className="flex flex-wrap justify-between items-center gap-2">
          <div className="flex items-center gap-2.5 sm:gap-3">
            <MenuNavegacion />
            <h1 className="text-2xl sm:text-3xl font-bold tracking-tight text-slate-900">
              Patrimonio
            </h1>
          </div>

          <Link
            href="/tasas"
            prefetch={false}
            className="bg-white hover:bg-slate-50 text-slate-800 font-medium text-xs sm:text-sm px-3 py-2 sm:px-4 sm:py-2.5 rounded-xl border border-slate-200 shadow-sm transition flex items-center gap-2 cursor-pointer"
          >
            <span>+ Registrar Tasa</span>
          </Link>
        </div>

        {/* Selectores superiores */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Moneda Base</label>
            <select
              value={monedaBase}
              onChange={(e) => handleCambiarBase(e.target.value)}
              className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-semibold text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            >
              {monedas.map((m) => (
                <option key={m.codigo} value={m.codigo}>
                  {m.codigo} - {m.nombre}
                </option>
              ))}
            </select>
          </div>

          <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Fecha de consulta</label>
            <input
              type="date"
              value={fechaConsulta}
              max={hoyStr}
              onChange={(e) => {
                setCargando(true);
                setFechaConsulta(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            />
          </div>
        </div>

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm shadow-sm text-center">
            {error}
          </div>
        )}

        {cargando ? (
          <div className="text-center py-8 text-slate-400 animate-pulse text-base">
            Calculando patrimonio...
          </div>
        ) : datosPatrimonio ? (
          <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-stretch">
            <div className="md:col-span-6 flex flex-col space-y-4">
              <div className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200">
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Cuentas registradas a la fecha
                </h3>
                <div className="max-h-36 overflow-y-auto pr-2 divide-y divide-slate-100">
                  {datosPatrimonio.cuentas.map((cta, idx) => (
                    <div key={idx} className="py-2.5 flex justify-between items-center text-sm gap-2">
                      <div>
                        <span className="font-semibold text-slate-900 block">{cta.nombre}</span>
                        <span className="text-xs text-slate-500 capitalize">
                          Moneda: {cta.moneda}
                        </span>
                      </div>
                      <span className="font-bold text-slate-900 whitespace-nowrap">
                        {simboloMoneda(cta.moneda)}{' '}
                        {formatearConDecimalesMoneda(cta.saldo, cta.moneda)}
                      </span>
                    </div>
                  ))}
                </div>
              </div>

              <div className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200">
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Subtotales por Moneda
                </h3>
                <div className="max-h-36 overflow-y-auto pr-2 space-y-2">
                  {datosPatrimonio.subtotales.map((sub, idx) => (
                    <div
                      key={idx}
                      className="bg-slate-50 border border-slate-100 p-3 rounded-xl flex justify-between items-center gap-2"
                    >
                      <span className="text-sm font-medium text-slate-600">{sub.moneda}</span>
                      <span className="text-sm font-bold text-slate-900 whitespace-nowrap">
                        {simboloMoneda(sub.moneda)}{' '}
                        {formatearConDecimalesMoneda(sub.total, sub.moneda)}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>

            <div className="md:col-span-6 flex flex-col space-y-4">
              {datosPatrimonio.consolidado && (
                <div className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200 flex flex-col">
                  <div>
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                      Total Consolidado en {monedaBase}
                    </h3>
                    <div className="text-2xl sm:text-3xl font-extrabold text-slate-900 mb-4 break-words">
                      {simboloMoneda(monedaBase)}{' '}
                      {formatearConDecimalesMoneda(datosPatrimonio.consolidado.total, monedaBase)}
                    </div>
                  </div>

                  {datosPatrimonio.consolidado.tasas_usadas.length > 0 && (
                    <div className="border-t border-slate-100 pt-3 mt-1">
                      <h4 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-2">
                        Tasas utilizadas
                      </h4>
                      <div className="max-h-36 overflow-y-auto pr-1 space-y-2 text-xs text-slate-700">
                        {datosPatrimonio.consolidado.tasas_usadas.map((t, idx) => (
                          <div
                            key={idx}
                            className="bg-slate-50 border border-slate-100 p-3 rounded-xl font-medium text-slate-700 w-full"
                          >
                            1 {t.origen} = {t.valor} {t.destino} (
                            {t.fecha ? t.fecha.split('-').reverse().join('/') : ''} - {t.fuente}){' '}
                            {t.inversa ? '[Inversa]' : ''}
                          </div>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              )}

              {datosPatrimonio.faltantes && datosPatrimonio.faltantes.length > 0 && (
                <div className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200 flex flex-col">
                  <div className="flex items-center gap-2 mb-3">
                    <span className="text-lg">⚠️</span>
                    <h4 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                      Atención: Falta información de tasas
                    </h4>
                  </div>
                  <div className="space-y-2 text-sm text-slate-700">
                    {datosPatrimonio.faltantes.map((f, idx) => (
                      <div
                        key={idx}
                        className="bg-slate-50 border border-slate-100 p-3 rounded-xl text-xs font-medium text-slate-700"
                      >
                        Falta una tasa de <span className="font-bold text-slate-900">{f.origen}</span> a{' '}
                        <span className="font-bold text-slate-900">{f.destino}</span> con fecha igual o
                        anterior al {f.hasta_fecha.split('-').reverse().join('/')}.
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>
        ) : null}

        {/* =========================================================
            BLOQUE 2: Gráficas de Composición y Evolución
           ========================================================= */}
        <div className="space-y-1">
          <h2 className="text-lg px-1 sm:text-xl font-bold text-slate-900">
            Análisis y evolución mensual
          </h2>
        </div>

        {/* Filtros de rango y cuenta */}
        <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
          <div className="bg-white p-3.5 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Desde</label>
            <input
              type="date"
              value={desde}
              max={hasta}
              onChange={(e) => {
                setCargandoInforme(true);
                setDesde(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 w-full"
            />
          </div>

          <div className="bg-white p-3.5 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Hasta</label>
            <input
              type="date"
              value={hasta}
              max={hoyStr}
              onChange={(e) => {
                setCargandoInforme(true);
                setHasta(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 w-full"
            />
          </div>

          <div className="bg-white p-3.5 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Cuenta</label>
            <select
              value={cuentaId}
              onChange={(e) => {
                setCargandoInforme(true);
                setCuentaId(e.target.value);
              }}
              className="bg-slate-50 border border-slate-300 rounded-xl px-2.5 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 w-full"
            >
              <option value="">Todas las cuentas</option>
              {cuentas.map((c, idx) => (
                <option key={c.id ?? `${c.nombre}-${idx}`} value={c.id ?? ''}>
                  {c.nombre} ({c.moneda})
                </option>
              ))}
            </select>
          </div>
        </div>

        {errorInforme && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm text-center">
            {errorInforme}
          </div>
        )}

        {cargandoInforme ? (
          <div className="text-center py-8 text-slate-400 animate-pulse text-sm">
            Cargando gráficas de patrimonio...
          </div>
        ) : sinDatosInforme ? (
          <div className="bg-white rounded-2xl p-8 shadow-sm border border-slate-200 text-center text-sm font-medium text-slate-500">
            sin datos
          </div>
        ) : informe ? (
          <div className="space-y-4">
            {faltantesMes.length > 0 && (
              <div
                role="alert"
                className="bg-amber-50 border border-amber-200 text-amber-900 p-4 rounded-2xl text-xs sm:text-sm space-y-1.5"
              >
                <p className="font-bold">
                  Atención: hay meses marcados por tasa de cambio faltante
                </p>
                <ul className="list-disc pl-5 space-y-1">
                  {faltantesMes.map((f) => (
                    <li key={`${f.mes}-${f.origen}-${f.destino}`}>
                      <span className="font-semibold">{f.mes}</span>: falta tasa de{' '}
                      <span className="font-semibold">{f.origen}</span> a{' '}
                      <span className="font-semibold">{f.destino}</span> hasta el{' '}
                      {formatearFechaCorta(f.hasta_fecha)}.
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {/* Gráfica de barras de composición */}
            <div className="bg-white rounded-2xl p-4 sm:p-5 shadow-sm border border-slate-200 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                  Composición al cierre ({baseActiva})
                </h3>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() => setModoComposicion('cuenta')}
                    className={`px-4 py-2 text-white rounded-xl text-xs sm:text-sm font-medium transition shadow-sm cursor-pointer ${
                      modoComposicion === 'cuenta'
                        ? 'bg-blue-600 hover:bg-blue-500'
                        : 'bg-blue-400/80 hover:bg-blue-400'
                    }`}
                  >
                    Por cuenta
                  </button>
                  <button
                    type="button"
                    onClick={() => setModoComposicion('moneda')}
                    className={`px-4 py-2 text-white rounded-xl text-xs sm:text-sm font-medium transition shadow-sm cursor-pointer ${
                      modoComposicion === 'moneda'
                        ? 'bg-blue-600 hover:bg-blue-500'
                        : 'bg-blue-400/80 hover:bg-blue-400'
                    }`}
                  >
                    Por moneda
                  </button>
                </div>
              </div>

              <div className="h-60 w-full">
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart
                    data={datosBarras}
                    margin={{ top: 8, right: 8, left: 0, bottom: 8 }}
                  >
                    <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
                    <XAxis dataKey="etiqueta" tick={{ fontSize: 11 }} />
                    <YAxis tick={{ fontSize: 11 }} width={48} />
                    <Bar dataKey="valorBase" fill="#2563eb" radius={[6, 6, 0, 0]} />
                  </BarChart>
                </ResponsiveContainer>
              </div>
              {barrasSinTasa.length > 0 && (
                <p className="text-xs font-medium text-amber-800 bg-amber-50 border border-amber-200 rounded-lg px-3 py-2">
                  Sin tasa a {baseActiva}, no se dibuja: {barrasSinTasa.join(', ')}.
                </p>
              )}

              <div className="overflow-x-auto border-t border-slate-100 pt-3">
                {modoComposicion === 'cuenta' ? (
                  <table className="w-full text-left border-collapse text-xs sm:text-sm">
                    <thead>
                      <tr className="border-b border-slate-200 text-slate-500">
                        <th className="py-2 pr-2 font-semibold">Cuenta</th>
                        <th className="py-2 px-2 font-semibold">Moneda</th>
                        <th className="py-2 px-2 font-semibold text-right">Saldo</th>
                        <th className="py-2 pl-2 font-semibold text-right">
                          Valor ({baseActiva})
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {informe.composicion.map((item, idx) => (
                        <tr key={`${item.cuenta}-${item.moneda}-${idx}`}>
                          <td className="py-2 pr-2 font-bold text-slate-900">
                            {item.cuenta}
                          </td>
                          <td className="py-2 px-2 font-bold text-slate-900">{item.moneda}</td>
                          <td className="py-2 px-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {simboloMoneda(item.moneda)}{' '}
                            {formatearConDecimalesMoneda(item.saldo, item.moneda)}
                          </td>
                          <td className="py-2 pl-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {item.valor_base
                              ? `${simboloMoneda(baseActiva)} ${formatearConDecimalesMoneda(
                                  item.valor_base,
                                  baseActiva
                                )}`
                              : 'Falta tasa'}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                ) : (
                  <table className="w-full text-left border-collapse text-xs sm:text-sm">
                    <thead>
                      <tr className="border-b border-slate-200 text-slate-500">
                        <th className="py-2 pr-2 font-semibold">Moneda</th>
                        <th className="py-2 px-2 font-semibold text-right">Total original</th>
                        <th className="py-2 pl-2 font-semibold text-right">
                          Valor ({baseActiva})
                        </th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                      {(informe.composicion_moneda ?? []).map((item) => (
                        <tr key={item.moneda}>
                          <td className="py-2 pr-2 font-bold text-slate-900">{item.moneda}</td>
                          <td className="py-2 px-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {simboloMoneda(item.moneda)}{' '}
                            {formatearConDecimalesMoneda(item.total_original, item.moneda)}
                          </td>
                          <td className="py-2 pl-2 text-right font-bold text-slate-900 whitespace-nowrap">
                            {item.valor_base
                              ? `${simboloMoneda(baseActiva)} ${formatearConDecimalesMoneda(
                                  item.valor_base,
                                  baseActiva
                                )}`
                              : 'Falta tasa'}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            </div>

            {/* Gráfica de línea de evolución mensual */}
            <div className="bg-white rounded-2xl p-4 sm:p-5 shadow-sm border border-slate-200 space-y-4">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Evolución mensual ({baseActiva})
              </h3>

              <div className="h-60 w-full">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart
                    data={datosLinea}
                    margin={{ top: 10, right: 8, left: 0, bottom: 8 }}
                  >
                    <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
                    <XAxis dataKey="mes" tick={{ fontSize: 11 }} />
                    <YAxis tick={{ fontSize: 11 }} width={48} />
                    <Line
                      type="monotone"
                      dataKey="total"
                      stroke="#2563eb"
                      strokeWidth={2.5}
                      connectNulls={false}
                      dot={{ r: 4, fill: '#2563eb' }}
                      activeDot={false}
                    />
                    {datosLinea
                      .filter((p) => p.faltante)
                      .map((p) => (
                        <ReferenceDot
                          key={`dot-faltante-${p.mes}`}
                          x={p.mes}
                          y="0"
                          r={6}
                          fill="#f59e0b"
                          stroke="#b45309"
                          strokeWidth={2}
                        />
                      ))}
                  </LineChart>
                </ResponsiveContainer>
              </div>

              <div className="overflow-x-auto border-t border-slate-100 pt-3">
                <table className="w-full text-left border-collapse text-xs sm:text-sm">
                  <thead>
                    <tr className="border-b border-slate-200 text-slate-500">
                      <th className="py-2 pr-3 font-semibold">Mes</th>
                      <th className="py-2 pl-3 font-semibold text-right">
                        Patrimonio ({baseActiva})
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {informe.evolucion.map((punto) => (
                      <tr key={punto.mes}>
                        <td className="py-2 pr-3 font-medium text-slate-900">
                          {punto.mes}
                        </td>
                        <td className="py-2 pl-3 text-right font-bold whitespace-nowrap">
                          {punto.faltante ? (
                            <span className="inline-block bg-amber-100 text-amber-900 font-sans text-xs px-2 py-0.5 rounded-lg">
                              Falta tasa {punto.faltante.origen} → {punto.faltante.destino}{' '}
                              (hasta {formatearFechaCorta(punto.faltante.hasta_fecha)})
                            </span>
                          ) : (
                            <span className="text-slate-900">
                              {simboloMoneda(baseActiva)}{' '}
                              {formatearConDecimalesMoneda(punto.total ?? '0', baseActiva)}
                            </span>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        ) : null}
      </div>
    </main>
  );
}
