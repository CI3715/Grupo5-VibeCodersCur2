'use client';

import { useState, useEffect } from 'react';
import {
  consultarGastoPorCategoria,
  type GastoCategoriaItem,
} from '../../services/gastoCategoriaService';
import { obtenerCuentas, type Cuenta } from '../../services/pingService';
import {
  obtenerMonedaBase,
  listarMonedas,
  type MonedaCatalogo,
} from '../../services/cambioService';
import { aUnidades, deUnidades, fechaDeHoy, formatearMonto } from '../../utils/montos';
import MenuNavegacion from '../../components/MenuNavegacion';

export default function PantallaGastoPorCategoria() {
  const hoyStr = fechaDeHoy();
  const primerDiaMes = `${hoyStr.slice(0, 7)}-01`;

  const [desde, setDesde] = useState(primerDiaMes);
  const [hasta, setHasta] = useState(hoyStr);
  const [cuentaId, setCuentaId] = useState<string>('');

  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [monedaBase, setMonedaBase] = useState('VES');
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [resultados, setResultados] = useState<GastoCategoriaItem[]>([]);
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

    consultarGastoPorCategoria({
      desde,
      hasta,
      cuenta_id: cuentaId || null,
    })
      .then((lista) => {
        if (!activo) return;
        setError(null);
        setResultados(lista);
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const e = err as { mensaje?: string };
        setError(e?.mensaje ?? 'No se pudo calcular el gasto por categoría.');
        setResultados([]);
      })
      .finally(() => {
        if (activo) setCargando(false);
      });

    return () => {
      activo = false;
    };
  }, [desde, hasta, cuentaId]);

  const toggleExpandir = (categoriaId: string) => {
    setExpandidas((prev) => ({ ...prev, [categoriaId]: !prev[categoriaId] }));
  };

  const formatearMontoBase = (valor: string | number | null | undefined) => {
    const monedaObj = monedas.find((m) => m.codigo === monedaBase);
    const decimales = monedaObj ? monedaObj.decimales : 2;
    // Sin Number(): el monto se formatea como texto, sin pasar por coma flotante.
    return formatearMonto(String(valor ?? '0'), decimales);
  };

  const simboloBase = () => {
    const m = monedas.find((mon) => mon.codigo === monedaBase);
    return m ? m.simbolo : monedaBase;
  };

  // Suma exacta; si a una categoría le falta una tasa, el total no se puede calcular.
  const decimalesBase = monedas.find((m) => m.codigo === monedaBase)?.decimales ?? 2;
  const tasaFaltanteTotal = resultados.find((item) => item.total === null)?.tasa_faltante;
  const totalGeneral = tasaFaltanteTotal
    ? null
    : deUnidades(
        resultados.reduce((acc, item) => acc + (aUnidades(item.total ?? '0', decimalesBase) ?? BigInt(0)), BigInt(0)),
        decimalesBase,
      );

  const renderMonto = (total: string | null, tasaFaltante?: string) =>
    total === null ? (
      <span className="text-sm font-semibold text-amber-700" title={tasaFaltante}>
        Sin calcular · falta la tasa {tasaFaltante}
      </span>
    ) : (
      <>
        {simboloBase()} {formatearMontoBase(total)}
      </>
    );

  const renderBadgeEstado = (estado?: string, limite?: string) => {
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

  return (
    <main className="h-screen overflow-hidden bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-2xl w-full h-full flex flex-col space-y-4">
        {/* Encabezado */}
        <div className="flex justify-between items-center mb-1 shrink-0">
          <div className="flex items-center gap-3 relative">
            <MenuNavegacion />

            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">
              Gasto por Categoría
            </h1>
          </div>
        </div>

        {/* Barra de Filtros: Rango de fechas, Cuenta y Moneda Base */}
        <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 space-y-3 shrink-0">
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Desde</label>
              <input
                type="date"
                value={desde}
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
                onChange={(e) => {
                  if (desde && e.target.value) setCargando(true);
                  setHasta(e.target.value);
                }}
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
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
              <label className="block text-xs font-medium text-slate-500 mb-1">Moneda Base</label>
              {/* Solo lectura: la base se cambia desde Tasas, no desde un informe. */}
              <div className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-semibold text-slate-900 w-full">
                {monedaBase} - {monedas.find((m) => m.codigo === monedaBase)?.nombre ?? ''}
              </div>
            </div>
          </div>
        </div>

        {/* Resumen total del período */}
        {!cargando && !error && resultados.length > 0 && (
          <div className="bg-white px-5 py-3.5 rounded-2xl shadow-sm border border-slate-200 flex justify-between items-center shrink-0">
            <span className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              Total gastado en el período
            </span>
            <span className="text-lg font-bold text-slate-900">
              {renderMonto(totalGeneral, tasaFaltanteTotal)}
            </span>
          </div>
        )}

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm shadow-sm text-center shrink-0">
            {error}
          </div>
        )}

        {/* Listado fijo deslizable de categorías */}
        {cargando ? (
          <div className="flex-1 flex items-center justify-center text-slate-400 animate-pulse text-lg">
            Calculando gastos por categoría...
          </div>
        ) : resultados.length === 0 ? (
          <div className="bg-white rounded-2xl p-10 shadow-sm border border-slate-200 text-center space-y-2">
            <p className="text-slate-700 font-semibold">Sin gastos registrados en este rango</p>
            <p className="text-sm text-slate-500">
              No hay movimientos de gasto categorizados entre las fechas seleccionadas.
            </p>
          </div>
        ) : (
          <div className="flex-1 min-h-0 overflow-y-auto pr-2 space-y-3 pb-2">
            {resultados.map((item) => {
              const tieneSubs = Array.isArray(item.subcategorias) && item.subcategorias.length > 0;
              const abierta = !!expandidas[item.categoria_id];

              return (
                <div
                  key={item.categoria_id}
                  className="bg-white rounded-2xl p-4 shadow-sm border border-slate-200 flex flex-col space-y-3"
                >
                  {/* Fila principal de categoría padre */}
                  <div className="flex justify-between items-start gap-3">
                    <div className="space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <h3 className="text-base font-bold text-slate-900">{item.categoria}</h3>

                        {item.archivada && (
                          <span className="text-[11px] font-medium px-2 py-0.5 rounded-full bg-slate-100 text-slate-500 border border-slate-200">
                            Archivada
                          </span>
                        )}

                        {renderBadgeEstado(item.estado, item.limite)}
                      </div>

                      {tieneSubs && (
                        <button
                          onClick={() => toggleExpandir(item.categoria_id)}
                          className="text-xs font-medium text-slate-900 hover:bg-slate-50 flex items-center gap-1 cursor-pointer pt-0.5"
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

                    <div className="text-right shrink-0">
                      <span className="text-lg font-bold text-slate-900 block">
                        {renderMonto(item.total, item.tasa_faltante)}
                      </span>
                    </div>
                  </div>

                  {/* Desglose desplegable de subcategorías */}
                  {tieneSubs && abierta && (
                    <div className="border-t border-slate-100 pt-2.5 pl-3 space-y-2">
                      {item.subcategorias.map((sub) => (
                        <div
                          key={sub.categoria_id}
                          className="flex justify-between items-center gap-2 bg-slate-50 px-3 py-2 rounded-xl border border-slate-200/70"
                        >
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-xs text-slate-400">↳</span>
                            <span className="text-sm font-medium text-slate-800">
                              {sub.categoria}
                            </span>
                            {sub.archivada && (
                              <span className="text-[10px] font-medium px-1.5 py-0.5 rounded-full bg-slate-200 text-slate-600">
                                Archivada
                              </span>
                            )}
                            {renderBadgeEstado(sub.estado, sub.limite)}
                          </div>

                          <span className="text-sm font-semibold text-slate-900 shrink-0">
                            {renderMonto(sub.total, sub.tasa_faltante)}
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
