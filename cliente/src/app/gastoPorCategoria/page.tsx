'use client';

import { useState, useEffect } from 'react';
import Link from 'next/link';
import {
  consultarGastoPorCategoria,
  type GastoCategoriaItem,
} from '../../services/gastoCategoriaService';
import { obtenerCuentas, type Cuenta } from '../../services/pingService';
import {
  obtenerMonedaBase,
  cambiarMonedaBase,
  listarMonedas,
  type MonedaCatalogo,
} from '../../services/cambioService';
import { estadoSesion, cerrarSesion, type DatosUsuario } from '../../services/authService';
import { fechaDeHoy } from '../../utils/montos';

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

  // Sesión y menú hamburguesa
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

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

  const cargarReporte = async () => {
    if (!desde || !hasta) return;
    setCargando(true);
    setError(null);
    try {
      const lista = await consultarGastoPorCategoria({
        desde,
        hasta,
        cuenta_id: cuentaId || null,
      });
      setResultados(lista);
    } catch (err: any) {
      setError(err?.mensaje ?? 'No se pudo calcular el gasto por categoría.');
      setResultados([]);
    } finally {
      setCargando(false);
    }
  };

  useEffect(() => {
    cargarReporte();
  }, [desde, hasta, cuentaId]);

  const handleCambiarBase = async (nuevaBase: string) => {
    try {
      await cambiarMonedaBase(nuevaBase);
      setMonedaBase(nuevaBase);
      await cargarReporte();
    } catch {
      setError('No se pudo cambiar la moneda base.');
    }
  };

  const toggleExpandir = (categoriaId: string) => {
    setExpandidas((prev) => ({ ...prev, [categoriaId]: !prev[categoriaId] }));
  };

  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {}
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
  };

  const formatearMontoBase = (valor: string | number | null | undefined) => {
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

  const totalGeneral = resultados.reduce((acc, item) => acc + Number(item.total || 0), 0);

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
                  <Link
                    href="/categorias"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Categorías
                  </Link>
                  <Link
                    href="/presupuestos"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Presupuestos
                  </Link>
                  <div className="block px-4 py-2.5 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                    Gasto por Categoría
                  </div>

                  {/* Sección Social */}
                  <button
                    onClick={() => setSubnivelSocialAbierto(!subnivelSocialAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center"
                  >
                    <span>Social</span>
                    <span
                      className={`text-xs text-slate-400 transform transition-transform ${
                        subnivelSocialAbierto ? 'rotate-90' : ''
                      }`}
                    >
                      ▶
                    </span>
                  </button>
                  {subnivelSocialAbierto && (
                    <div className="bg-white border-y border-slate-100 py-1">
                      <Link
                        href="/amigos"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Amigos
                      </Link>
                      <Link
                        href="/grupos"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition"
                      >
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
                    <span
                      className={`text-xs text-slate-400 shrink-0 transform transition-transform ${
                        subnivelRespaldoAbierto ? 'rotate-90' : ''
                      }`}
                    >
                      ▶
                    </span>
                  </button>
                  {subnivelRespaldoAbierto && (
                    <div className="bg-white border-y border-slate-100 py-1">
                      <Link
                        href="/exportar"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Exportar libro
                      </Link>
                      <Link
                        href="/importar"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Importar una copia
                      </Link>
                      <Link
                        href="/sincronizacion"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Sincronización entre dispositivos
                      </Link>
                    </div>
                  )}

                  {!sesionActiva ? (
                    <Link
                      href="/login"
                      onClick={() => setMenuAbierto(false)}
                      className="block px-4 py-2.5 text-sm font-medium text-blue-600 hover:bg-slate-50 transition"
                    >
                      Iniciar sesión
                    </Link>
                  ) : (
                    <div>
                      <Link
                        href="/perfil"
                        onClick={() => setMenuAbierto(false)}
                        className="block px-4 py-2.5 text-sm font-medium text-blue-600 border-b border-slate-100 hover:bg-slate-50 transition truncate"
                      >
                        {usuario?.nombre_visible}
                      </Link>
                      <button
                        onClick={handleCerrarSesionManual}
                        className="w-full text-left px-4 py-2.5 text-sm font-medium text-rose-600 hover:bg-rose-50 transition cursor-pointer"
                      >
                        Cerrar sesión
                      </button>
                    </div>
                  )}
                </div>
              )}
            </div>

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
                onChange={(e) => setDesde(e.target.value)}
                className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-medium text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
              />
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-500 mb-1">Hasta</label>
              <input
                type="date"
                value={hasta}
                onChange={(e) => setHasta(e.target.value)}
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
                onChange={(e) => setCuentaId(e.target.value)}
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

        {/* Resumen total del período */}
        {!cargando && !error && resultados.length > 0 && (
          <div className="bg-white px-5 py-3.5 rounded-2xl shadow-sm border border-slate-200 flex justify-between items-center shrink-0">
            <span className="text-xs font-semibold uppercase tracking-wider text-slate-500">
              Total gastado en el período
            </span>
            <span className="text-lg font-bold text-slate-900">
              {simboloBase()} {formatearMontoBase(totalGeneral)}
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
                          className="text-xs font-medium text-blue-600 hover:text-blue-800 flex items-center gap-1 cursor-pointer pt-0.5"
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
                        {simboloBase()} {formatearMontoBase(item.total)}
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
                            {simboloBase()} {formatearMontoBase(sub.total)}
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
