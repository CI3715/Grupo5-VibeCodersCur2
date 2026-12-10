'use client';

import { useState, useEffect, useMemo } from 'react';
import {
  ResponsiveContainer,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  ReferenceLine,
} from 'recharts';
import MenuNavegacion from '../../../components/MenuNavegacion';
import {
  informeGastoCategoria,
  type GastoCategoriaInforme,
  type EstadoLimite,
  type Faltante,
} from '../../../services/informesService';
import { obtenerCuentas, type Cuenta } from '../../../services/pingService';
import {
  obtenerMonedaBase,
  cambiarMonedaBase,
  listarMonedas,
  type MonedaCatalogo,
} from '../../../services/cambioService';
import { fechaDeHoy, formatearMonto } from '../../../utils/montos';

function formatearFechaCorta(fechaIso: string): string {
  const partes = fechaIso.split('-');
  if (partes.length !== 3) return fechaIso;
  return `${partes[2]}/${partes[1]}/${partes[0]}`;
}

export default function PantallaGastoPorCategoria() {
  const hoyStr = fechaDeHoy();
  const primerDiaMes = `${hoyStr.slice(0, 7)}-01`;

  const [desde, setDesde] = useState(primerDiaMes);
  const [hasta, setHasta] = useState(hoyStr);
  const [cuentaId, setCuentaId] = useState<string>('');
  const [categoriaSeleccionadaId, setCategoriaSeleccionadaId] = useState<string>('');

  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [monedaBase, setMonedaBase] = useState('USD');
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [resultados, setResultados] = useState<GastoCategoriaInforme[]>([]);
  const [expandidas, setExpandidas] = useState<Record<string, boolean>>({});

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

    informeGastoCategoria({
      desde,
      hasta,
      cuenta_id: cuentaId || null,
    })
      .then((lista) => {
        if (!activo) return;
        setError(null);
        setResultados(lista);
        setCategoriaSeleccionadaId((prev) =>
          prev && lista.some((c) => c.categoria_id === prev) ? prev : ''
        );
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const msg =
          typeof err === 'string'
            ? err
            : err && typeof err === 'object' && 'mensaje' in err
              ? String((err as { mensaje: string }).mensaje)
              : 'No se pudo calcular el gasto por categoría.';
        setError(msg);
        setResultados([]);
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

  const toggleExpandir = (categoriaId: string) => {
    setExpandidas((prev) => ({ ...prev, [categoriaId]: !prev[categoriaId] }));
  };

  const decimalesBase = useMemo(() => {
    const monedaObj = monedas.find((m) => m.codigo === monedaBase);
    return monedaObj ? monedaObj.decimales : 2;
  }, [monedas, monedaBase]);

  const formatearMontoBase = (valor: string | undefined) => {
    return formatearMonto(valor ?? '0', decimalesBase);
  };

  const simboloBase = () => {
    const m = monedas.find((mon) => mon.codigo === monedaBase);
    return m ? m.simbolo : monedaBase;
  };

  const categoriaPadreActiva = useMemo(() => {
    if (!categoriaSeleccionadaId) return null;
    return resultados.find((item) => item.categoria_id === categoriaSeleccionadaId) ?? null;
  }, [resultados, categoriaSeleccionadaId]);

  const resultadosVisibles = useMemo(() => {
    if (!categoriaPadreActiva) return resultados;
    return [categoriaPadreActiva];
  }, [resultados, categoriaPadreActiva]);

  // Tabla de valores exactos debajo de la gráfica (categorías + subcategorías)
  const filasTabla = useMemo(() => {
    if (categoriaPadreActiva) {
      const subs = categoriaPadreActiva.subcategorias ?? [];
      if (subs.length > 0) {
        return [
          { ...categoriaPadreActiva, esSub: false },
          ...subs.map((sub) => ({ ...sub, esSub: true })),
        ];
      }
      return [{ ...categoriaPadreActiva, esSub: false }];
    }

    const filas: Array<GastoCategoriaInforme & { esSub: boolean }> = [];
    for (const cat of resultados) {
      filas.push({ ...cat, esSub: false });
      for (const sub of cat.subcategorias ?? []) {
        filas.push({ ...sub, esSub: true });
      }
    }
    return filas;
  }, [resultados, categoriaPadreActiva]);

  const renderMonto = (total?: string, faltante?: Faltante) =>
    faltante || total === undefined ? (
      <span className="inline-block bg-amber-100 text-amber-900 text-xs font-semibold px-2 py-0.5 rounded-lg">
        {faltante
          ? `Falta tasa ${faltante.origen} → ${faltante.destino} (hasta ${formatearFechaCorta(
              faltante.hasta_fecha
            )})`
          : 'Sin calcular'}
      </span>
    ) : (
      <>
        {simboloBase()} {formatearMontoBase(total)}
      </>
    );

  const renderBadgeEstado = (estado?: EstadoLimite, limite?: string) => {
    if (!limite || !estado) return null;

    if (estado === 'en_orden') {
      return (
        <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-emerald-50 text-emerald-700 border border-emerald-200">
          En orden · Límite {simboloBase()} {formatearMontoBase(limite)}
        </span>
      );
    }
    if (estado === 'cerca') {
      return (
        <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-amber-50 text-amber-700 border border-amber-200">
          Cerca · Límite {simboloBase()} {formatearMontoBase(limite)}
        </span>
      );
    }
    if (estado === 'excedido') {
      return (
        <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-rose-50 text-rose-700 border border-rose-200">
          Excedido · Límite {simboloBase()} {formatearMontoBase(limite)}
        </span>
      );
    }
    return (
      <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-slate-100 text-slate-600 border border-slate-300">
        Sin calcular · Límite {simboloBase()} {formatearMontoBase(limite)}
      </span>
    );
  };

  // Gráfica: todas las categorías padre, o desglose de subcategorías (o monto de la padre) al seleccionar una
  const datosGrafica = useMemo(() => {
    if (categoriaPadreActiva) {
      const subsValidas = (categoriaPadreActiva.subcategorias ?? []).filter(
        (sub) => sub.total !== undefined && !sub.faltante
      );
      if (subsValidas.length > 0) {
        return subsValidas.map((sub) => ({
          etiqueta: sub.categoria,
          monto: sub.total ?? '0',
          limite: sub.limite ?? null,
        }));
      }
      if (categoriaPadreActiva.total !== undefined && !categoriaPadreActiva.faltante) {
        return [
          {
            etiqueta: categoriaPadreActiva.categoria,
            monto: categoriaPadreActiva.total,
            limite: categoriaPadreActiva.limite ?? null,
          },
        ];
      }
      return [];
    }

    return resultados
      .filter((item) => item.total !== undefined && !item.faltante)
      .map((item) => ({
        etiqueta: item.categoria,
        monto: item.total ?? '0',
        limite: item.limite ?? null,
      }));
  }, [resultados, categoriaPadreActiva]);

  const limiteGrafica = useMemo(() => {
    if (categoriaPadreActiva?.limite) {
      return categoriaPadreActiva.limite;
    }
    const conLimite = datosGrafica
      .map((d) => d.limite)
      .filter((l): l is string => l !== null && l !== '');
    if (conLimite.length === 0) return null;
    const primero = conLimite[0];
    return conLimite.every((l) => l === primero) ? primero : null;
  }, [datosGrafica, categoriaPadreActiva]);

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 px-3 py-5 sm:px-6 md:p-10 flex flex-col items-center">
      <div className="max-w-4xl w-full flex-1 flex flex-col space-y-4 pb-6">
        {/* Encabezado */}
        <div className="flex justify-between items-center mb-1 shrink-0">
          <div className="flex items-center gap-2.5 sm:gap-3">
            <MenuNavegacion />
            <h1 className="text-2xl sm:text-3xl font-bold tracking-tight text-slate-900">
              Gasto por categoría
            </h1>
          </div>
        </div>

        {/* Barra de Filtros: Rango de fechas, Cuenta, Categoría padre y Moneda Base */}
        <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 space-y-3 shrink-0">
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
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
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              />
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Hasta</label>
              <input
                type="date"
                value={hasta}
                max={hoyStr}
                onChange={(e) => {
                  if (desde && e.target.value) setCargando(true);
                  setHasta(e.target.value);
                }}
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">
                Filtrar por cuenta
              </label>
              <select
                value={cuentaId}
                onChange={(e) => {
                  if (desde && hasta) setCargando(true);
                  setCuentaId(e.target.value);
                }}
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              >
                <option value="">Todas las cuentas</option>
                {cuentas.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.nombre} ({c.moneda})
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Categoría</label>
              <select
                value={categoriaSeleccionadaId}
                onChange={(e) => {
                  const nuevaId = e.target.value;
                  setCategoriaSeleccionadaId(nuevaId);
                  if (nuevaId) {
                    setExpandidas((prev) => ({ ...prev, [nuevaId]: true }));
                  }
                }}
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              >
                <option value="">Todas las categorías</option>
                {resultados.map((cat) => (
                  <option key={cat.categoria_id} value={cat.categoria_id}>
                    {cat.categoria}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Moneda Base</label>
              <select
                value={monedaBase}
                onChange={(e) => handleCambiarBase(e.target.value)}
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-semibold text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              >
                {Array.isArray(monedas) && monedas.length > 0 ? (
                  monedas.map((m) => (
                    <option key={m.codigo} value={m.codigo}>
                      {m.codigo} - {m.nombre}
                    </option>
                  ))
                ) : (
                  <option value={monedaBase}>{monedaBase}</option>
                )}
              </select>
            </div>
          </div>
        </div>

        {/* Gráfica + Tabla de valores exactos */}
        {!cargando && !error && resultadosVisibles.length > 0 && (
          <div className="bg-white rounded-2xl p-4 sm:p-5 shadow-sm border border-slate-200 space-y-4 shrink-0">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                {categoriaPadreActiva
                  ? (categoriaPadreActiva.subcategorias ?? []).length > 0
                    ? `Subcategorías de ${categoriaPadreActiva.categoria} (${monedaBase})`
                    : `Gasto en ${categoriaPadreActiva.categoria} (${monedaBase})`
                  : `Barras por categoría (${monedaBase})`}
              </h3>
              {limiteGrafica !== null && (
                <span className="text-xs font-semibold text-rose-600">
                  Límite presupuesto: {simboloBase()} {formatearMontoBase(limiteGrafica)}
                </span>
              )}
            </div>

            {datosGrafica.length > 0 && (
              <div className="h-52 w-full">
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart
                    data={datosGrafica}
                    margin={{ top: 8, right: 8, left: 0, bottom: 8 }}
                  >
                    <CartesianGrid strokeDasharray="3 3" stroke="#e2e8f0" />
                    <XAxis dataKey="etiqueta" tick={{ fontSize: 11 }} />
                    <YAxis tick={{ fontSize: 11 }} width={56} />
                    {limiteGrafica !== null && (
                      <ReferenceLine
                        y={limiteGrafica}
                        stroke="#dc2626"
                        strokeDasharray="4 4"
                        strokeWidth={2}
                      />
                    )}
                    <Bar dataKey="monto" fill="#2563eb" radius={[6, 6, 0, 0]} />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            )}

            {/* Tabla de valores exactos debajo de la gráfica */}
            <div className="overflow-x-auto border-t border-slate-100 pt-3">
              <table className="w-full text-left border-collapse text-xs sm:text-sm">
                <thead>
                  <tr className="border-b border-slate-200 text-slate-500">
                    <th className="py-2 pr-2 font-semibold">Categoría</th>
                    <th className="py-2 px-2 font-semibold text-right">Límite ({monedaBase})</th>
                    <th className="py-2 pl-2 font-semibold text-right">Gasto ({monedaBase})</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {filasTabla.map((fila) => (
                    <tr
                      key={`${fila.esSub ? 'sub' : 'cat'}-${fila.categoria_id}`}
                      className={fila.esSub ? 'bg-slate-50/60' : ''}
                    >
                      <td
                        className={`py-2 pr-2 ${
                          fila.esSub
                            ? 'pl-4 font-medium text-slate-700'
                            : 'font-bold text-slate-900'
                        }`}
                      >
                        {fila.esSub ? `↳ ${fila.categoria}` : fila.categoria}
                      </td>
                      <td className="py-2 px-2 text-right font-medium text-slate-600 whitespace-nowrap">
                        {fila.limite
                          ? `${simboloBase()} ${formatearMontoBase(fila.limite)}`
                          : '—'}
                      </td>
                      <td className="py-2 pl-2 text-right font-bold text-slate-900 whitespace-nowrap">
                        {renderMonto(fila.total, fila.faltante)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm shadow-sm text-center shrink-0">
            {error}
          </div>
        )}

        {/* Listado desplegable con estado de presupuesto */}
        {cargando ? (
          <div className="py-10 flex items-center justify-center text-slate-400 animate-pulse text-lg">
            Calculando gastos por categoría...
          </div>
        ) : resultadosVisibles.length === 0 ? (
          <div className="bg-white rounded-2xl p-8 shadow-sm border border-slate-200 text-center text-sm font-medium text-slate-500">
            sin datos
          </div>
        ) : (
          <div className="bg-slate-200/50 rounded-2xl p-3 border border-slate-200/80 max-h-[420px] overflow-y-auto pr-2 space-y-3">
            {resultadosVisibles.map((item) => {
              const tieneSubs = Array.isArray(item.subcategorias) && item.subcategorias.length > 0;
              const abierta = !!expandidas[item.categoria_id];

              return (
                <div
                  key={item.categoria_id}
                  className="bg-white rounded-2xl p-4 shadow-sm border border-slate-200 flex flex-col space-y-3"
                >
                  {/* Fila principal de categoría padre */}
                  <div className="flex flex-col sm:flex-row sm:justify-between sm:items-start gap-2">
                    <div className="space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <h3 className="text-base font-bold text-slate-900">{item.categoria}</h3>
                        {renderBadgeEstado(item.estado, item.limite)}
                      </div>

                      {tieneSubs && (
                        <button
                          onClick={() => toggleExpandir(item.categoria_id)}
                          className="text-xs font-medium text-slate-900 hover:text-slate-900 flex items-center gap-1 cursor-pointer pt-0.5"
                        >
                          <span>{abierta ? '▼' : '▶'}</span>
                          <span>
                            {abierta
                              ? 'Ocultar subcategorías'
                              : `Ver desglose (${item.subcategorias.length} subcategorías)`}
                          </span>
                        </button>
                      )}
                    </div>

                    <div className="sm:text-right shrink-0">
                      <span className="text-lg font-bold text-slate-900 block">
                        {renderMonto(item.total, item.faltante)}
                      </span>
                      {tieneSubs && (
                        <span className="text-[11px] text-slate-400">Acumulado total</span>
                      )}
                    </div>
                  </div>

                  {/* Desglose desplegable de subcategorías */}
                  {tieneSubs && abierta && (
                    <div className="border-t border-slate-100 pt-2.5 pl-3 space-y-2">
                      {item.subcategorias.map((sub) => (
                        <div
                          key={sub.categoria_id}
                          className="flex flex-col sm:flex-row sm:justify-between sm:items-center gap-1.5 bg-slate-50 px-3 py-2 rounded-xl border border-slate-200/70"
                        >
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-xs text-slate-400">↳</span>
                            <span className="text-sm font-medium text-slate-800">
                              {sub.categoria}
                            </span>
                            {renderBadgeEstado(sub.estado, sub.limite)}
                          </div>

                          <span className="text-sm font-semibold text-slate-900 shrink-0">
                            {renderMonto(sub.total, sub.faltante)}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </main>
  );
}
