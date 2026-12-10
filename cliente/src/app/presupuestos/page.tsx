'use client';

import { useState, useEffect } from 'react';
import {
  listarPresupuestos,
  definirPresupuesto,
  quitarPresupuesto,
  type PresupuestoItem,
} from '../../services/presupuestosService';
import { listarCategorias, opcionesCategoria, type Categoria } from '../../services/categoriasService';
import {
  obtenerMonedaBase,
  listarMonedas,
  type MonedaCatalogo,
} from '../../services/cambioService';
import { fechaDeHoy, formatearMonto } from '../../utils/montos';
import MenuNavegacion from '../../components/MenuNavegacion';

type ErrorPresupuesto = { campo?: string; mensaje?: string };

export default function PantallaPresupuestos() {
  const hoyStr = fechaDeHoy();
  const [fechaConsulta, setFechaConsulta] = useState(hoyStr);
  const mesConsulta = fechaConsulta.slice(0, 7);

  const [monedaBase, setMonedaBase] = useState('VES');
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [presupuestos, setPresupuestos] = useState<PresupuestoItem[]>([]);
  const [categoriasGasto, setCategoriasGasto] = useState<Categoria[]>([]);

  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Modal / formulario de crear o editar presupuesto
  const [modalAbierto, setModalAbierto] = useState(false);
  const [categoriaIdForm, setCategoriaIdForm] = useState('');
  const [editandoCategoria, setEditandoCategoria] = useState<string | null>(null);
  const [limiteForm, setLimiteForm] = useState('');
  const [umbralForm, setUmbralForm] = useState('80');
  const [errorForm, setErrorForm] = useState<{ campo?: string; mensaje: string } | null>(null);
  const [guardando, setGuardando] = useState(false);

  useEffect(() => {
    async function init() {
      try {
        const [listaMonedas, baseActual, cats] = await Promise.all([
          listarMonedas(),
          obtenerMonedaBase(),
          listarCategorias(false),
        ]);
        setMonedas(listaMonedas);
        setMonedaBase(baseActual);
        setCategoriasGasto(cats.filter((c) => c.tipo === 'gasto' && !c.archivada));
      } catch (e) {
        console.error(e);
      }
    }
    init();
  }, []);

  const cargarPresupuestos = async (mes: string) => {
    setCargando(true);
    setError(null);
    try {
      const lista = await listarPresupuestos(mes);
      setPresupuestos(lista);
    } catch (err: unknown) {
      const e = err as ErrorPresupuesto;
      setError(e?.mensaje ?? 'Error al cargar los presupuestos del mes.');
    } finally {
      setCargando(false);
    }
  };

  useEffect(() => {
    if (mesConsulta.length !== 7) return;
    let activo = true;

    listarPresupuestos(mesConsulta)
      .then((lista) => {
        if (!activo) return;
        setError(null);
        setPresupuestos(lista);
      })
      .catch((err: unknown) => {
        if (!activo) return;
        const e = err as ErrorPresupuesto;
        setError(e?.mensaje ?? 'Error al cargar los presupuestos del mes.');
      })
      .finally(() => {
        if (activo) setCargando(false);
      });

    return () => {
      activo = false;
    };
  }, [mesConsulta]);

  const abrirModalNuevo = () => {
    setEditandoCategoria(null);
    setCategoriaIdForm(categoriasGasto[0]?.id ?? '');
    setLimiteForm('');
    setUmbralForm('80');
    setErrorForm(null);
    setModalAbierto(true);
  };

  const abrirModalEditar = (item: PresupuestoItem) => {
    setEditandoCategoria(item.categoria);
    setCategoriaIdForm(item.categoria_id);
    setLimiteForm(item.limite);
    setUmbralForm(String(item.umbral));
    setErrorForm(null);
    setModalAbierto(true);
  };

  const handleGuardarPresupuesto = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorForm(null);
    setGuardando(true);
    try {
      await definirPresupuesto({
        categoria_id: categoriaIdForm,
        limite: limiteForm,
        umbral: Number(umbralForm),
      });
      setModalAbierto(false);
      await cargarPresupuestos(mesConsulta);
    } catch (err: unknown) {
      const e = err as ErrorPresupuesto;
      setErrorForm({
        campo: e?.campo,
        mensaje: e?.mensaje ?? 'No se pudo guardar el presupuesto.',
      });
    } finally {
      setGuardando(false);
    }
  };

  const handleQuitarPresupuesto = async (categoriaId: string) => {
    try {
      await quitarPresupuesto(categoriaId);
      await cargarPresupuestos(mesConsulta);
    } catch (err: unknown) {
      const e = err as ErrorPresupuesto;
      setError(e?.mensaje ?? 'No se pudo quitar el presupuesto.');
    }
  };

  // Cada presupuesto guarda su moneda; por defecto, la base.
  const formatearMontoBase = (valor: string | number | null, codigo = monedaBase) => {
    const monedaObj = monedas.find((m) => m.codigo === codigo);
    const decimales = monedaObj ? monedaObj.decimales : 2;
    // Sin Number(): el monto se formatea como texto, sin pasar por coma flotante.
    return formatearMonto(String(valor ?? '0'), decimales);
  };

  const simboloBase = (codigo = monedaBase) => {
    const m = monedas.find((mon) => mon.codigo === codigo);
    return m ? m.simbolo : codigo;
  };

  return (
    <main className="h-screen overflow-hidden bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-2xl w-full h-full flex flex-col space-y-4">
        {/* Encabezado */}
        <div className="flex flex-wrap justify-between items-center gap-3 mb-2 shrink-0">
          <div className="flex items-center gap-3 relative">
            <MenuNavegacion />

            <div>
              <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Presupuestos</h1>
            </div>
          </div>

          <button
            onClick={abrirModalNuevo}
            className="bg-white hover:bg-slate-50 text-slate-800 font-medium text-sm px-4 py-2.5 rounded-xl border border-slate-200 shadow-sm transition flex items-center gap-2 cursor-pointer"
          >
            <span>+ Definir Presupuesto</span>
          </button>
        </div>

        {/* Barra de controles: Moneda Base y Fecha de consulta */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4 shrink-0">
          <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Moneda Base</label>
            {/* Solo lectura: la base se cambia desde Tasas, no desde aquí. */}
            <div className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-semibold text-slate-900 w-full">
              {monedaBase} - {monedas.find((m) => m.codigo === monedaBase)?.nombre ?? ''}
            </div>
          </div>

          <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <div className="flex justify-between items-center mb-1">
              <label className="text-xs font-medium text-slate-500">Fecha de consulta</label>
            </div>
            <input
              type="date"
              value={fechaConsulta}
              onChange={(e) => {
                const nuevaFecha = e.target.value;
                if (nuevaFecha.slice(0, 7) !== mesConsulta && nuevaFecha.slice(0, 7).length === 7) {
                  setCargando(true);
                }
                setFechaConsulta(nuevaFecha);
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

        {/* Listado de Presupuestos */}
        {cargando ? (
          <div className="text-center py-12 text-slate-400 animate-pulse text-lg">
            Calculando avance de presupuestos...
          </div>
        ) : presupuestos.length === 0 ? (
          <div className="bg-white rounded-2xl p-10 shadow-sm border border-slate-200 text-center space-y-2">
            <p className="text-slate-700 font-semibold">No hay presupuestos activos para este mes</p>
            <p className="text-sm text-slate-500">
              Define un límite mensual sobre tus categorías de gasto para recibir avisos antes de excederte.
            </p>
          </div>
        ) : (
          <div className="flex-1 min-h-0 overflow-y-auto pr-2 space-y-4">
            {presupuestos.map((item) => {
              const pct = Math.min(item.porcentaje ?? 0, 100);

              return (
                <div
                  key={item.categoria_id}
                  className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200 flex flex-col justify-between space-y-3"
                >
                  {/* Cabecera de la tarjeta */}
                  <div className="flex flex-wrap justify-between items-start gap-2">
                    <div>
                      <div className="flex items-center gap-2">
                        <h3 className="text-base font-bold text-slate-900">{item.categoria}</h3>
                        {item.estado === 'excedido' && (
                          <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-rose-100 text-rose-700 border border-rose-200">
                            Excedido
                          </span>
                        )}
                        {item.estado === 'cerca' && (
                          <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-amber-100 text-amber-800 border border-amber-200">
                            Cerca del límite
                          </span>
                        )}
                        {item.estado !== 'excedido' &&
                          item.estado !== 'cerca' &&
                          item.estado !== 'sin_calcular' && (
                            <span className="text-[11px] font-semibold px-2 py-0.5 rounded-full bg-emerald-100 text-emerald-700 border border-emerald-200">
                              En orden
                            </span>
                          )}
                      </div>
                      <p className="text-xs text-slate-500 mt-0.5">
                        Límite: {simboloBase(item.moneda)} {formatearMontoBase(item.limite, item.moneda)} · Umbral de aviso: {item.umbral}%
                      </p>
                      {item.estado === 'excedido' && item.excedido && (
                        <p className="text-xs font-semibold text-rose-600 mt-0.5">
                          Excedido por {simboloBase(item.moneda)} {formatearMontoBase(item.excedido, item.moneda)}
                        </p>
                      )}
                    </div>

                    <div className="flex items-center gap-2">
                      <button
                        onClick={() => abrirModalEditar(item)}
                        className="text-xs font-medium text-slate-700 hover:text-slate-900 bg-slate-50 hover:bg-slate-100 border border-slate-200 px-3 py-1.5 rounded-lg transition cursor-pointer"
                      >
                        Editar límite
                      </button>
                      <button
                        onClick={() => handleQuitarPresupuesto(item.categoria_id)}
                        className="text-xs font-medium text-rose-600 hover:text-rose-800 hover:bg-rose-50 px-2.5 py-1.5 rounded-lg transition cursor-pointer"
                      >
                        Quitar
                      </button>
                    </div>
                  </div>

                  {/* Cuerpo: Barra de progreso o aviso de tasa faltante */}
                  {item.estado === 'sin_calcular' ? (
                    <div className="bg-amber-50 border border-amber-200 rounded-xl p-3 text-xs text-amber-800 flex justify-between items-center gap-2">
                      <span>
                        ⚠️ No se puede calcular el porcentaje porque falta la tasa:{' '}
                        <strong className="font-bold">{item.tasa_faltante}</strong>
                      </span>
                    </div>
                  ) : (
                    <div className="space-y-1.5">
                      <div className="flex justify-between text-xs font-semibold">
                        <span className="text-slate-700">
                          Gastado: {simboloBase(item.moneda)} {formatearMontoBase(item.gastado, item.moneda)}
                        </span>
                        <span
                          className={
                            item.estado === 'excedido'
                              ? 'text-rose-600'
                              : item.estado === 'cerca'
                                ? 'text-amber-600'
                                : 'text-slate-700'
                          }
                        >
                          {item.porcentaje}%
                        </span>
                      </div>

                      <div className="w-full h-3 bg-slate-100 rounded-full overflow-hidden border border-slate-200">
                        <div
                          style={{ width: `${pct}%` }}
                          className={`h-full transition-all duration-300 ${
                            item.estado === 'excedido'
                              ? 'bg-rose-500'
                              : item.estado === 'cerca'
                                ? 'bg-amber-500'
                                : 'bg-emerald-500'
                          }`}
                        />
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Modal para Definir / Editar Presupuesto */}
      {modalAbierto && (
        <div className="fixed inset-0 bg-slate-900/40 flex items-center justify-center p-4 z-50">
          <div className="bg-white rounded-2xl border border-slate-200 shadow-xl max-w-md w-full p-6 space-y-4">
            <div className="flex justify-between items-center">
              <h2 className="text-lg font-bold text-slate-900">
                {editandoCategoria
                  ? `Editar presupuesto · ${editandoCategoria}`
                  : 'Configurar Presupuesto Mensual'}
              </h2>
              <button
                onClick={() => setModalAbierto(false)}
                className="text-slate-400 hover:text-slate-700 font-bold cursor-pointer"
              >
                ✕
              </button>
            </div>

            <form onSubmit={handleGuardarPresupuesto} className="space-y-4">
              {!editandoCategoria && (
                <div>
                  <label className="block text-xs font-medium text-slate-600 mb-1">
                    Categoría o subcategoría de gasto
                  </label>
                  <select
                    value={categoriaIdForm}
                    onChange={(e) => setCategoriaIdForm(e.target.value)}
                    className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
                  >
                    {opcionesCategoria(categoriasGasto).map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.etiqueta}
                      </option>
                    ))}
                  </select>
                  {errorForm?.campo === 'categoria_id' && (
                    <p className="text-xs text-rose-600 mt-1">{errorForm.mensaje}</p>
                  )}
                </div>
              )}

              <div>
                <label className="block text-xs font-medium text-slate-600 mb-1">
                  Límite mensual en {monedaBase} ({simboloBase()})
                </label>
                <input
                  type="text"
                  inputMode="decimal"
                  placeholder="60000.00"
                  value={limiteForm}
                  onChange={(e) => setLimiteForm(e.target.value)}
                  className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
                />
                {errorForm?.campo === 'limite' && (
                  <p className="text-xs text-rose-600 mt-1">{errorForm.mensaje}</p>
                )}
              </div>

              <div>
                <label className="block text-xs font-medium text-slate-600 mb-1">
                  Umbral de aviso (1% a 99%, por defecto 80%)
                </label>
                <input
                  type="number"
                  min={1}
                  max={99}
                  value={umbralForm}
                  onChange={(e) => setUmbralForm(e.target.value)}
                  className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
                />
                {errorForm?.campo === 'umbral' && (
                  <p className="text-xs text-rose-600 mt-1">{errorForm.mensaje}</p>
                )}
              </div>

              {errorForm && !errorForm.campo && (
                <p className="text-xs text-rose-600 bg-rose-50 p-2.5 rounded-lg border border-rose-200">
                  {errorForm.mensaje}
                </p>
              )}

              <div className="flex justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setModalAbierto(false)}
                  className="px-4 py-2 text-sm font-medium text-slate-600 hover:bg-slate-100 rounded-xl transition cursor-pointer"
                >
                  Cancelar
                </button>
                <button
                  type="submit"
                  disabled={guardando}
                  className="px-5 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-medium transition shadow-sm shadow-blue-500/20 cursor-pointer"
                >
                  {guardando ? 'Guardando...' : 'Guardar'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </main>
  );
}
