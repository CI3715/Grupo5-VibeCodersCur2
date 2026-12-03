'use client';

import { useState, useEffect } from 'react';

import { 
  obtenerMonedas, 
  obtenerCuentas, 
  crearCuenta, 
  Cuenta, 
  Subtotal 
} from '../services/pingService';
import { MonedaCatalogo } from '../services/cambioService';

import { 
  estadoSesion, 
  cerrarSesion, 
  DatosUsuario 
} from '../services/authService';

import Link from 'next/link';

import type { TipoMovimiento } from '../services/movimientosService';
import DetalleCuentaModal from '../components/detalleCuentaModal';
import FormularioMovimiento from '../components/FormularioMovimiento';
import FormularioCategoria from '../components/FormularioCategoria';
import DialogoCorregir from '../components/DialogoCorregir';

export default function Home() {
  const [cuentas, setCuentas] = useState<Cuenta[]>([]);
  const [subtotales, setSubtotales] = useState<Subtotal[]>([]);
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [cargando, setCargando] = useState(true);
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);
  
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

  // Estados de autenticación y sesión
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [sesionVencida, setSesionVencida] = useState(false);

  // Estados de modales y vistas
  const [cuentaSeleccionada, setCuentaSeleccionada] = useState<Cuenta | null>(null);
  const [mostrarModal, setMostrarModal] = useState(false);
  const [nombre, setNombre] = useState('');
  const [tipo, setTipo] = useState<'efectivo' | 'banco' | 'billetera' | 'tarjeta'>('efectivo');
  const [monedaSeleccionada, setMonedaSeleccionada] = useState('VES');
  const [saldoInicial, setSaldoInicial] = useState('0.00');
  
  const [erroresForm, setErroresForm] = useState<{ [key: string]: string }>({});

  // Formularios y avisos de la Entrega 3
  const [registrandoEn, setRegistrandoEn] = useState<Cuenta | null>(null);
  const [mostrarNuevaCategoria, setMostrarNuevaCategoria] = useState(false);
  const [aviso, setAviso] = useState<string | null>(null);
  const [corrigiendo, setCorrigiendo] = useState<{
    cuenta: Cuenta;
    movimiento: { id: string; tipo: TipoMovimiento; monto: string; fecha: string; categoria: string };
  } | null>(null);
  const [versionDetalle, setVersionDetalle] = useState(0);

  const monedaDe = (codigo: string) => {
    const m = monedas.find((mon) => mon.codigo === codigo);
    return { codigo, simbolo: m ? m.simbolo : codigo, decimales: m ? m.decimales : 2 };
  };
  
  const formatearMonto = (valor: string | number): string => {
    const str = String(valor ?? '').trim();
    if (!str) return '0,00';

    const [enteraRaw, decimalRaw = ''] = str.split('.');
    const enteraFormateada = enteraRaw.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
    const decimalFormateada = (decimalRaw + '00').slice(0, 2);

    return `${enteraFormateada},${decimalFormateada}`;
  };

  const cargarDatos = async () => {
    setCargando(true);
    setErrorGeneral(null);
    try {
      const [listaMonedas, respuestaCuentas] = await Promise.all([
        obtenerMonedas(),
        obtenerCuentas(),
      ]);

      setMonedas(listaMonedas);
      if (listaMonedas.length > 0 && !monedaSeleccionada) {
        setMonedaSeleccionada(listaMonedas[0].codigo);
      }
      setCuentas(respuestaCuentas.cuentas);
      setSubtotales(respuestaCuentas.subtotales);
    } catch {
      setErrorGeneral('No se pudo cargar la información de las cuentas.');
    } finally {
      setCargando(false);
    }

    // Verificar sesión de forma independiente a las cuentas locales
    try {
      const estadoSesionActual = await estadoSesion();
      setSesionActiva(estadoSesionActual.activa);
      setUsuario(estadoSesionActual.usuario);
      setSesionVencida(estadoSesionActual.vencida);
    } catch {
      setSesionActiva(false);
      setUsuario(null);
      setSesionVencida(false);
    }
  };

  useEffect(() => {
    cargarDatos();
  }, []);

  const handleCrearCuenta = async (e: React.FormEvent) => {
    e.preventDefault();
    setErroresForm({});

    try {
      await crearCuenta({
        nombre: nombre.trim(),
        tipo,
        moneda: monedaSeleccionada,
        saldo_inicial: saldoInicial,
      });

      setNombre('');
      setSaldoInicial('0.00');
      setMostrarModal(false);
      await cargarDatos();
    } catch (err: any) {
      if (err && typeof err === 'object' && err.campo) {
        setErroresForm({ [err.campo]: err.mensaje || 'Error en el campo' });
      } else {
        setErroresForm({ general: err?.toString() || 'Ocurrió un error al crear la cuenta' });
      }
    }
  };

  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Ignorar si el servidor no responde; limpiamos sesión local
    }
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
  };

  const obtenerColorPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'bg-emerald-500';
      case 'banco': return 'bg-blue-600';
      case 'billetera': return 'bg-amber-500';
      case 'tarjeta': return 'bg-purple-600';
      default: return 'bg-slate-500';
    }
  };
  
  const obtenerBordeHoverPorTipo = (tipo: string) => {
    switch (tipo) {
      case 'efectivo': return 'hover:border-emerald-500';
      case 'banco': return 'hover:border-blue-600';
      case 'billetera': return 'hover:border-amber-500';
      case 'tarjeta': return 'hover:border-purple-600';
      default: return 'hover:border-slate-400';
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-2xl w-full flex flex-col">
        
        {/* Banner de Sesión Vencida */}
        {sesionVencida && (
          <div className="bg-amber-50 border border-amber-200 text-amber-800 p-3 rounded-xl text-sm mb-3 flex justify-between items-center font-medium shrink-0">
            <span>
              Tu sesión venció, inicia sesión de nuevo.{' '}
              <Link href="/login" className="font-semibold underline hover:text-amber-950">
                Ir a iniciar sesión
              </Link>
            </span>
            <button onClick={() => setSesionVencida(false)} className="font-bold cursor-pointer">✕</button>
          </div>
        )}

        {/* Encabezado Principal con Menú Hamburguesa interactivo */}
        <div className="flex flex-wrap justify-between items-center mb-6 gap-4 shrink-0">
          <div className="flex items-center gap-3 relative">
            
            {/* Menú Hamburguesa */}
            <div>
              <button
                onClick={() => {
                  setMenuAbierto(!menuAbierto);
                  if (menuAbierto) 
                  setSubnivelSocialAbierto(false);
                  setSubnivelRespaldoAbierto(false);
                }}
                aria-label="Menú de navegación"
                className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
              >
                ☰
              </button>

              {menuAbierto && (
                <div className="absolute left-0 mt-2 w-72 bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50">
                  <div className="block px-4 py-2.5 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                    Mis Cuentas
                  </div>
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
                  <Link
                    href="/presupuestos"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Presupuestos
                  </Link>

                  {/* Sección Social (Entrega 6) */}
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
                      <Link
                        href="/amigos"
                        onClick={() => {
                          setMenuAbierto(false);
                          setSubnivelSocialAbierto(false);
                        }}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Amigos
                      </Link>
                      <Link
                        href="/grupos"
                        onClick={() => {
                          setMenuAbierto(false);
                          setSubnivelSocialAbierto(false);
                        }}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Grupos
                      </Link>
                    </div>
                  )}
                  
                  {/* Sección Sincronización y copia de seguridad personal */}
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
                       <Link
                          href="/exportar"
                          onClick={() => {
                            setMenuAbierto(false);
                            setSubnivelRespaldoAbierto(false);
                          }}
                          className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                       >
                          Exportar libro
                       </Link>
                       <Link
                           href="/importar"
                           onClick={() => {
                             setMenuAbierto(false);
                             setSubnivelRespaldoAbierto(false);
                           }}
                           className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                         >
                           Importar una copia
                      </Link>
                      <Link
                         href="/sincronizacion"
                         onClick={() => {
                           setMenuAbierto(false);
                           setSubnivelRespaldoAbierto(false);
                         }}
                         className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                       >
                         Sincronización entre dispositivos
                       </Link>
                     </div>
                    )}

                  {/* Opciones de Autenticación Condicionales */}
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
                        className="block px-4 py-2.5 text-sm font-medium text-blue-600 bg-white border-b border-slate-100 hover:bg-slate-50 transition truncate"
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

            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Mis Cuentas</h1>
          </div>

          <div className="flex gap-2 items-center">
           {/* <button
              onClick={() => setMostrarNuevaCategoria(true)}
              className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-4 py-2.5 rounded-xl transition shadow-sm flex items-center gap-2 cursor-pointer"
            >
              <span className="text-lg leading-none">+</span> Nueva categoría
            </button>*/}
            <button
              onClick={() => { setErroresForm({}); setMostrarModal(true); }}
              className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-4 py-2.5 rounded-xl transition shadow-sm flex items-center gap-2 cursor-pointer"
            >
              <span className="text-lg leading-none">+</span> Nueva cuenta
            </button>
          </div>
        </div>

        {aviso && (
          <div className="bg-emerald-50 border border-emerald-200 text-emerald-800 p-3 rounded-xl text-sm mb-4 shadow-sm shrink-0 flex justify-between items-center gap-3">
            <span>{aviso}</span>
            <button
              onClick={() => setAviso(null)}
              aria-label="Cerrar aviso"
              className="shrink-0 hover:text-emerald-950 cursor-pointer"
            >
              ✕
            </button>
          </div>
        )}

        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm mb-4 text-center shadow-sm shrink-0">
            {errorGeneral}
          </div>
        )}

        {/* Contenido Principal */}
        {cargando ? (
          <div className="flex-1 flex items-center justify-center text-center text-slate-400 text-lg animate-pulse py-20">
            Cargando cuentas...
          </div>
        ) : cuentas.length === 0 ? (
          <div className="bg-white border border-slate-200/80 rounded-2xl p-12 text-center flex flex-col items-center justify-center space-y-4 shadow-sm my-auto">
            <div className="w-14 h-14 rounded-full bg-slate-100 flex items-center justify-center text-slate-400 text-xl mb-1">
              📂
            </div>
            <div>
              <h3 className="font-bold text-slate-900 text-lg mb-1">No hay cuentas registradas</h3>
              <p className="text-slate-500 text-sm max-w-xs mx-auto">
                Crea tu primera cuenta para empezar a registrar tus movimientos.
              </p>
            </div>
          </div>
        ) : (
          <div className="flex flex-col space-y-4 pb-6">
            
            {/* Lista de cuentas con scroll vertical independiente */}
            <div className="max-h-[45vh] overflow-y-auto pr-2 space-y-4">
              {cuentas.map((cta, index) => {
                const monObj = monedas.find((m) => m.codigo === cta.moneda);
                const simbolo = monObj ? monObj.simbolo : cta.moneda;
                const colorClase = obtenerColorPorTipo(cta.tipo);
                const bordeHoverClase = obtenerBordeHoverPorTipo(cta.tipo);

                return (
                  <div 
                    key={cta.id || index} 
                    onClick={() => setCuentaSeleccionada(cta)}
                    className={`bg-white border border-slate-200/80 ${bordeHoverClase} rounded-2xl p-5 shadow-sm relative overflow-hidden flex flex-col justify-between cursor-pointer transition hover:shadow-md`}
                  >
                    <div className={`absolute left-0 top-0 bottom-0 w-2 ${colorClase}`} />

                    <div className="pl-2">
                      <div className="flex justify-between items-start mb-3">
                        <div>
                          <h3 className="font-bold text-lg text-slate-900">{cta.nombre}</h3>
                          <span className="text-xs font-medium text-slate-600 capitalize">
                            {cta.tipo === 'billetera' ? 'Billetera digital' : cta.tipo}
                          </span>
                        </div>
                      </div>

                      <div className="mt-2 flex justify-between items-end gap-3">
                        <span className="text-2xl font-bold text-slate-900 block">
                          {simbolo} {formatearMonto(cta.saldo)}
                        </span>
                        {cta.id && (
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              setRegistrandoEn(cta);
                            }}
                            className="shrink-0 bg-blue-600 hover:bg-blue-500 text-white text-sm font-medium px-3 py-1.5 rounded-xl transition shadow-sm shadow-blue-500/20 cursor-pointer"
                          >
                            + Movimiento
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>

            {/* Resumen Global de Subtotales */}
            <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm mt-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                Resumen Global de Subtotales por Moneda
              </h3>
              <div className="space-y-2 text-sm text-slate-700">
                {subtotales.map((sub, idx) => {
                  const monObj = monedas.find((m) => m.codigo === sub.moneda);
                  const simbolo = monObj ? monObj.simbolo : sub.moneda;
                  const nombreMoneda = monObj ? monObj.nombre : sub.moneda;

                  return (
                    <div key={idx} className="flex justify-between py-1 border-b border-slate-100 last:border-0">
                      <span className="text-slate-600">{nombreMoneda} ({sub.moneda}):</span>
                      <span className="font-semibold text-slate-900">
                        {simbolo} {formatearMonto(sub.total)}
                      </span>
                    </div>
                  );
                })}
              </div>
            </div>

          </div>
        )}

        {/* Modal de Detalle de Cuenta */}
        {cuentaSeleccionada && (
          <DetalleCuentaModal
            key={`${cuentaSeleccionada.id}-${versionDetalle}`}
            cuenta={cuentaSeleccionada}
            moneda={monedaDe(cuentaSeleccionada.moneda)}
            onCerrar={() => setCuentaSeleccionada(null)}
            onAbrirModalCrearMovimiento={(cta) => setRegistrandoEn(cta)}
            onAbrirModalCorregir={(movimiento) => setCorrigiendo({ cuenta: cuentaSeleccionada, movimiento })}
          />
        )}

        {/* Modal de Creación de Cuenta */}
        {mostrarModal && (
          <div className="fixed inset-0 bg-slate-900/40 backdrop-blur-xs flex items-center justify-center p-4 z-50">
            <div className="bg-white border border-slate-200 rounded-2xl p-6 max-w-md w-full shadow-xl">
              <h2 className="text-xl font-bold mb-4 text-slate-900">Crear Nueva Cuenta</h2>

              {erroresForm.general && (
                <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4">
                  {erroresForm.general}
                </div>
              )}

              <form onSubmit={handleCrearCuenta} className="space-y-4">
                <div>
                  <label className="block text-xs font-medium text-slate-500 mb-1">Nombre</label>
                  <input
                    type="text"
                    value={nombre}
                    onChange={(e) => setNombre(e.target.value)}
                    placeholder="Ej. Cartera, Cuenta nómina"
                    className={`w-full bg-slate-50 border rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none transition ${
                      erroresForm.nombre ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 focus:border-blue-500 focus:bg-white'
                    }`}
                  />
                  {erroresForm.nombre && (
                    <span className="text-xs text-rose-600 mt-1 block font-medium">{erroresForm.nombre}</span>
                  )}
                </div>

                <div>
                  <label className="block text-xs font-medium text-slate-500 mb-1">Tipo</label>
                  <select
                    value={tipo}
                    onChange={(e) => setTipo(e.target.value as any)}
                    className={`w-full bg-slate-50 border rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none transition ${
                      erroresForm.tipo ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 focus:border-blue-500 focus:bg-white'
                    }`}
                  >
                    <option value="efectivo">Efectivo</option>
                    <option value="banco">Banco</option>
                    <option value="billetera">Billetera digital</option>
                    <option value="tarjeta">Tarjeta</option>
                  </select>
                  {erroresForm.tipo && (
                    <span className="text-xs text-rose-600 mt-1 block font-medium">{erroresForm.tipo}</span>
                  )}
                </div>

                <div>
                  <label className="block text-xs font-medium text-slate-500 mb-1">Moneda</label>
                  <select
                    value={monedaSeleccionada}
                    onChange={(e) => setMonedaSeleccionada(e.target.value)}
                    className={`w-full bg-slate-50 border rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none transition ${
                      erroresForm.moneda ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 focus:border-blue-500 focus:bg-white'
                    }`}
                  >
                    {monedas.map((m) => (
                      <option key={m.codigo} value={m.codigo}>
                        {m.nombre} ({m.codigo})
                      </option>
                    ))}
                  </select>
                  {erroresForm.moneda && (
                    <span className="text-xs text-rose-600 mt-1 block font-medium">{erroresForm.moneda}</span>
                  )}
                </div>

                <div>
                  <label className="block text-xs font-medium text-slate-500 mb-1">Saldo inicial</label>
                  <input
                    type="text"
                    value={saldoInicial}
                    onChange={(e) => setSaldoInicial(e.target.value)}
                    placeholder="0.00"
                    className={`w-full bg-slate-50 border rounded-xl p-2.5 text-slate-900 text-sm focus:outline-none transition ${
                      erroresForm.saldo_inicial ? 'border-rose-500 bg-rose-50/30' : 'border-slate-300 focus:border-blue-500 focus:bg-white'
                    }`}
                  />
                  {erroresForm.saldo_inicial && (
                    <span className="text-xs text-rose-600 mt-1 block font-medium">{erroresForm.saldo_inicial}</span>
                  )}
                </div>

                <div className="flex justify-end space-x-3 pt-4 border-t border-slate-100">
                  <button
                    type="button"
                    onClick={() => setMostrarModal(false)}
                    className="px-4 py-2 bg-slate-100 hover:bg-slate-200 text-slate-700 rounded-xl text-sm font-medium transition cursor-pointer"
                  >
                    Cancelar
                  </button>
                  <button
                    type="submit"
                    className="px-5 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-medium transition shadow-sm shadow-blue-500/20 cursor-pointer"
                  >
                    Guardar
                  </button>
                </div>
              </form>
            </div>
          </div>
        )}

        {/* Modales de la Entrega 3 y adaptacion para la 9 */}
        {registrandoEn && registrandoEn.id && (
          <FormularioMovimiento
            cuenta={{ id: registrandoEn.id, nombre: registrandoEn.nombre, saldo: registrandoEn.saldo }}
            moneda={monedaDe(registrandoEn.moneda)}
            onCerrar={() => setRegistrandoEn(null)}
            onRegistrado={async (movimiento) => {
              const baseAviso = movimiento.saldo_negativo
                ? `Movimiento registrado. ${registrandoEn.nombre} quedó en negativo.`
                : `Movimiento registrado en ${registrandoEn.nombre}.`;

              const textoAvisos =
                Array.isArray(movimiento.avisos) && movimiento.avisos.length > 0
                  ? ' ' +
                    movimiento.avisos
                      .map((a) => {
                        const s = monedaDe(a.moneda).simbolo;
                        const gastado = `${s} ${formatearMonto(a.gastado)} de ${s} ${formatearMonto(a.limite)}`;
                        return a.tipo === 'excedido'
                          ? `⚠️ Presupuesto de «${a.categoria}» excedido por ${s} ${formatearMonto(a.excedido ?? '0')} (${gastado}).`
                          : `⚠️ Presupuesto de «${a.categoria}» cerca del límite (${gastado}).`;
                      })
                      .join(' ')
                  : '';

             setAviso(baseAviso + textoAvisos);
             setRegistrandoEn(null);
             setVersionDetalle((v) => v + 1);
             await cargarDatos();
            }}
          />
        )}

        {mostrarNuevaCategoria && (
          <FormularioCategoria
            onCerrar={() => setMostrarNuevaCategoria(false)}
            onCreada={() => {
              setMostrarNuevaCategoria(false);
              setAviso('Categoría creada.');
            }}
          />
        )}

        {corrigiendo && (
          <DialogoCorregir
            cuenta={{
              nombre: corrigiendo.cuenta.nombre,
              saldo: (cuentas.find((c) => c.id === corrigiendo.cuenta.id) ?? corrigiendo.cuenta).saldo,
            }}
            moneda={monedaDe(corrigiendo.cuenta.moneda)}
            movimiento={corrigiendo.movimiento}
            onCerrar={() => setCorrigiendo(null)}
            onCorregido={async () => {
              setAviso(`Movimiento corregido: se registró un ajuste en ${corrigiendo.cuenta.nombre}.`);
              setCorrigiendo(null);
              setVersionDetalle((v) => v + 1);
              await cargarDatos();
            }}
          />
        )}

      </div>
    </main>
  );
}
