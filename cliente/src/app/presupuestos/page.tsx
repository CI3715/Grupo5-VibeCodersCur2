'use client';

import { useState, useEffect } from 'react';
import Link from 'next/link';
import {
  listarPresupuestos,
  definirPresupuesto,
  quitarPresupuesto,
  type PresupuestoItem,
} from '../../services/presupuestosService';
import { listarCategorias, type Categoria } from '../../services/categoriasService';
import {
  obtenerMonedaBase,
  cambiarMonedaBase,
  listarMonedas,
  type MonedaCatalogo,
} from '../../services/cambioService';
import { estadoSesion, cerrarSesion, type DatosUsuario } from '../../services/authService';
import { fechaDeHoy } from '../../utils/montos';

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

  // Sesión y menú hamburguesa
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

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

      try {
        const sesion = await estadoSesion();
        if (!sesion.vencida) {
          setSesionActiva(sesion.activa);
          setUsuario(sesion.usuario);
        }
      } catch {
        setSesionActiva(false);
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
    } catch (err: any) {
      setError(err?.mensaje ?? 'Error al cargar los presupuestos del mes.');
    } finally {
      setCargando(false);
    }
  };

  const handleCambiarBase = async (nuevaBase: string) => {
    try {
      await cambiarMonedaBase(nuevaBase);
      setMonedaBase(nuevaBase);
      await cargarPresupuestos(mesConsulta);
    } catch {
      setError('No se pudo cambiar la moneda base.');
    }
  };

  useEffect(() => {
    if (mesConsulta.length === 7) {
      cargarPresupuestos(mesConsulta);
    }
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
    } catch (err: any) {
      setErrorForm({
        campo: err?.campo,
        mensaje: err?.mensaje ?? 'No se pudo guardar el presupuesto.',
      });
    } finally {
      setGuardando(false);
    }
  };

  const handleQuitarPresupuesto = async (categoriaId: string) => {
    try {
      await quitarPresupuesto(categoriaId);
      await cargarPresupuestos(mesConsulta);
    } catch (err: any) {
      setError(err?.mensaje ?? 'No se pudo quitar el presupuesto.');
    }
  };

  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {}
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
  };

  const formatearMontoBase = (valor: string | number | null) => {
    const monedaObj = monedas.find((m) => m.codigo === monedaBase);
    const decimales = monedaObj ? monedaObj.decimales : 2;
    const num = Number(valor || 0);
    return num.toLocaleString('es-VE', {
      minimumFractionDigits: decimales,
      maximumFractionDigits: decimales,
    });
  };

  const simboloBase = () => {
    const m = monedas.find((mon) => mon.codigo === monedaBase);
    return m ? m.simbolo : monedaBase;
  };

  return (
    <main className="h-screen overflow-hidden bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-2xl w-full h-full flex flex-col space-y-4">
        {/* Encabezado */}
        <div className="flex justify-between items-center mb-2 shrink-0">
          <div className="flex items-center gap-3 relative">
            {/* Menú Hamburguesa */}
            <div>
              <button
                onClick={() => {
                  setMenuAbierto(!menuAbierto);
                  if (menuAbierto) {
                    setSubnivelSocialAbierto(false);
                    setSubnivelRespaldoAbierto(false);
                  }
                }}
                aria-label="Menú de navegación"
                className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
              >
                ☰
              </button>

              {menuAbierto && (
                <div className="absolute left-0 mt-2 w-72 bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50">
                  <Link
                    href="/"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Mis Cuentas
                  </Link>
                  <Link
                    href="/patrimonio"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Patrimonio
                  </Link>
                  <Link
                    href="/tasas"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Tasas
                  </Link>

                  {/* Nuevas rutas de la Entrega 9 */}
                  <Link
                    href="/categorias"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Categorías y subcategorías
                  </Link>
                  <Link
                    href="/gastoPorCategoria"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Gasto por Categoría
                  </Link>
                  <div className="block px-4 py-2.5 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                    Presupuestos
                  </div>

                  {/* Sección Social */}
                  <button
                    onClick={() => setSubnivelSocialAbierto(!subnivelSocialAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center"
                  >
                    <span>Social</span>
                    <span className={`text-xs text-slate-400 transform transition-transform ${subnivelSocialAbierto ? 'rotate-90' : ''}`}>
                      ▶
                    </span>
                  </button>
                  {subnivelSocialAbierto && (
                    <div className="bg-white border-y border-slate-100 py-1">
                      <Link href="/amigos" onClick={() => setMenuAbierto(false)} className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition">
                        Amigos
                      </Link>
                      <Link href="/grupos" onClick={() => setMenuAbierto(false)} className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition">
                        Grupos
                      </Link>
                    </div>
                  )}

                  {/* Sección Respaldo */}
                  <button
                    onClick={() => setSubnivelRespaldoAbierto(!subnivelRespaldoAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                  >
                    <span className="leading-snug">Sincronización y copia de seguridad personal</span>
                    <span className={`text-xs text-slate-400 shrink-0 transform transition-transform ${subnivelRespaldoAbierto ? 'rotate-90' : ''}`}>
                      ▶
                    </span>
                  </button>
                  {subnivelRespaldoAbierto && (
                    <div className="bg-white border-y border-slate-100 py-1">
                      <Link href="/exportar" onClick={() => setMenuAbierto(false)} className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition">
                        Exportar libro
                      </Link>
                      <Link href="/importar" onClick={() => setMenuAbierto(false)} className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition">
                        Importar una copia
                      </Link>
                      <Link href="/sincronizacion" onClick={() => setMenuAbierto(false)} className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition">
                        Sincronización entre dispositivos
                      </Link>
                    </div>
                  )}

                  {!sesionActiva ? (
                    <Link href="/login" onClick={() => setMenuAbierto(false)} className="block px-4 py-2.5 text-sm font-medium text-blue-600 hover:bg-slate-50 transition">
                      Iniciar sesión
                    </Link>
                  ) : (
                    <div>
                      <Link href="/perfil" onClick={() => setMenuAbierto(false)} className="block px-4 py-2.5 text-sm font-medium text-blue-600 border-b border-slate-100 hover:bg-slate-50 transition truncate">
                        {usuario?.nombre_visible}
                      </Link>
                      <button onClick={handleCerrarSesionManual} className="w-full text-left px-4 py-2.5 text-sm font-medium text-rose-600 hover:bg-rose-50 transition cursor-pointer">
                        Cerrar sesión
                      </button>
                    </div>
                  )}
                </div>
              )}
            </div>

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
            <div className="flex justify-between items-center mb-1">
              <label className="text-xs font-medium text-slate-500">Fecha de consulta</label>
            </div>
            <input
              type="date"
              value={fechaConsulta}
              onChange={(e) => setFechaConsulta(e.target.value)}
              className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            />
          </div>
        </div>

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm shadow-sm text-center">
            {error}
          </div>
        )}

        {/* Listado de Presupuestos (mismo ancho que Mis Cuentas, 4 tarjetas visibles + barra deslizadora) */}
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
                        Límite: {simboloBase()} {formatearMontoBase(item.limite)} · Umbral de aviso: {item.umbral}%
                      </p>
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
                          Gastado: {simboloBase()} {formatearMontoBase(item.gastado)}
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
                     {categoriasGasto.map((c) => (
                       <option key={c.id} value={c.id}>
                         {c.padre_id ? `↳ ${c.nombre}` : c.nombre}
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
