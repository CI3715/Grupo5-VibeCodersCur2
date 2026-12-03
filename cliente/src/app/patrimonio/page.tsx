'use client';

import { useState, useEffect } from 'react';
import { 
  consultarPatrimonio,  
  RespuestaPatrimonio 
} from '../../services/pingService';

import { 
  obtenerMonedaBase, 
  cambiarMonedaBase, 
  listarMonedas,
  MonedaCatalogo 
} from '../../services/cambioService';

import { 
  estadoSesion, 
  cerrarSesion, 
  DatosUsuario 
} from '../../services/authService';

import { fechaDeHoy } from '../../utils/montos';
import Link from 'next/link';

export default function PantallaPatrimonio() {
  const hoyStr = fechaDeHoy();
  
  const [fechaConsulta, setFechaConsulta] = useState(hoyStr);
  const [monedaBase, setMonedaBase] = useState('USD');
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [datosPatrimonio, setDatosPatrimonio] = useState<RespuestaPatrimonio | null>(null);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Estados de autenticación y sesión (autónomos respecto al patrimonio local)
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [avisoSesionVencida, setAvisoSesionVencida] = useState<string | null>(null);

  // Menú hamburguesa
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

  useEffect(() => {
    async function init() {
      // Cargar catálogo y moneda base local (siempre funciona sin servidor)
      try {
        const [listaMonedas, baseActual] = await Promise.all([
          listarMonedas(),
          obtenerMonedaBase(),
        ]);
        setMonedas(listaMonedas);
        setMonedaBase(baseActual);
      } catch (e) {
        console.error(e);
      }

      // Verificar sesión de forma independiente: si el servidor está caído,
      // Patrimonio sigue funcionando sin mostrar errores de red.
      try {
        const estadoSesionActual = await estadoSesion();
        if (estadoSesionActual.vencida) {
          setSesionActiva(false);
          setUsuario(null);
          setAvisoSesionVencida('Tu sesión venció, inicia sesión de nuevo');
        } else {
          setSesionActiva(estadoSesionActual.activa);
          setUsuario(estadoSesionActual.usuario);
        }
      } catch {
        setSesionActiva(false);
        setUsuario(null);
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
    } catch (err: any) {
      setError(typeof err === 'string' ? err : 'Error al consultar el patrimonio histórico.');
    } finally {
      setCargando(false);
    }
  };

  useEffect(() => {
    cargarPatrimonio(fechaConsulta);
  }, [fechaConsulta]);

  const handleCambiarBase = async (nuevaBase: string) => {
    try {
      await cambiarMonedaBase(nuevaBase);
      setMonedaBase(nuevaBase);
      await cargarPatrimonio(fechaConsulta);
    } catch {
      setError('No se pudo cambiar la moneda base.');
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

  const formatearConDecimalesMoneda = (valor: string | number, codigoMoneda: string) => {
    const monedaObj = monedas.find(m => m.codigo === codigoMoneda);
    const decimales = monedaObj ? monedaObj.decimales : 2;
    const num = Number(valor || 0);
    return num.toLocaleString('es-VE', {
      minimumFractionDigits: decimales,
      maximumFractionDigits: decimales,
    });
  };

  const simboloMoneda = (codigo: string) => {
    const m = monedas.find(mon => mon.codigo === codigo);
    return m ? m.simbolo : codigo;
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-4">
        
        <div className="flex justify-between items-center mb-2 shrink-0">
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
                  <Link
                    href="/"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Mis Cuentas
                  </Link>
                  <div className="block px-4 py-2.5 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                    Patrimonio
                  </div>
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

            <div>
              <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Patrimonio</h1>
            </div>
          </div>

          <Link
            href="/tasas" 
            className="bg-white hover:bg-slate-50 text-slate-800 font-medium text-sm px-4 py-2.5 rounded-xl border border-slate-200 shadow-sm transition flex items-center gap-2 cursor-pointer"
          >
            <span>+ Registrar Tasa</span>
          </Link>
        </div>

        {/* Banner discreto si la sesión expiró (Entrega 5) sin bloquear Patrimonio */}
        {avisoSesionVencida && (
          <div className="bg-amber-50 border border-amber-200 text-amber-800 p-3 rounded-xl text-sm flex justify-between items-center">
            <span>
              {avisoSesionVencida}.{' '}
              <Link href="/login" className="font-semibold underline hover:text-amber-950">
                Ir a iniciar sesión
              </Link>
            </span>
            <button onClick={() => setAvisoSesionVencida(null)} className="font-bold cursor-pointer">✕</button>
          </div>
        )}

        {/* Controles de Moneda Base y Fecha de Consulta */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Moneda Base</label>
            <select 
              value={monedaBase}
              onChange={(e) => handleCambiarBase(e.target.value)}
              className="bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm font-semibold text-slate-900 focus:outline-none focus:border-blue-500 cursor-pointer w-full"
            >
              {monedas.map(m => (
                <option key={m.codigo} value={m.codigo}>{m.codigo} - {m.nombre}</option>
              ))}
            </select>
          </div>

          <div className="bg-white p-4 rounded-2xl shadow-sm border border-slate-200 flex flex-col justify-between">
            <label className="text-xs font-medium text-slate-500 mb-1">Fecha de consulta</label>
            <input 
              type="date"
              value={fechaConsulta}
              max={hoyStr}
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

        {cargando ? (
          <div className="text-center py-12 text-slate-400 animate-pulse text-lg">Calculando patrimonio...</div>
        ) : datosPatrimonio ? (
          <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-stretch">
            
            {/* Columna Izquierda: Cuentas + Subtotales */}
            <div className="md:col-span-6 flex flex-col space-y-4">
              <div className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200">
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Cuentas registradas a la fecha
                </h3>
                <div className="max-h-36 overflow-y-auto pr-2 divide-y divide-slate-100">
                  {datosPatrimonio.cuentas.map((cta, idx) => (
                    <div key={idx} className="py-2.5 flex justify-between items-center text-sm">
                      <div>
                        <span className="font-semibold text-slate-900 block">{cta.nombre}</span>
                        <span className="text-xs text-slate-500 capitalize">Moneda: {cta.moneda}</span>
                      </div>
                      <span className="font-bold text-slate-900">
                        {simboloMoneda(cta.moneda)} {formatearConDecimalesMoneda(cta.saldo, cta.moneda)}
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
                    <div key={idx} className="bg-slate-50 border border-slate-100 p-3 rounded-xl flex justify-between items-center">
                      <span className="text-sm font-medium text-slate-600">{sub.moneda}</span>
                      <span className="text-sm font-bold text-slate-900">
                        {simboloMoneda(sub.moneda)} {formatearConDecimalesMoneda(sub.total, sub.moneda)}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>

             
            {/* Columna Derecha: Consolidado y/o Faltantes */}
            <div className="md:col-span-6 flex flex-col space-y-4">
              {datosPatrimonio.consolidado && (
                 <div className="bg-white rounded-2xl p-5 shadow-sm border border-slate-200 flex flex-col">
                    <div>
                        <h3 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
          Total Consolidado en {monedaBase}
                        </h3>
                        <div className="text-3xl font-extrabold text-slate-900 mb-4">
          {simboloMoneda(monedaBase)} {formatearConDecimalesMoneda(datosPatrimonio.consolidado.total, monedaBase)}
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
                                   1 {t.origen} = {t.valor} {t.destino} ({t.fecha ? t.fecha.split('-').reverse().join('/') : ''} - {t.fuente}) {t.inversa ? '[Inversa]' : ''}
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
                    <span className="font-bold text-slate-900">{f.destino}</span> con fecha igual o anterior al{' '}
                    {f.hasta_fecha.split('-').reverse().join('/')}.
                 </div>
              ))}
            </div>
         </div>
        )}
       </div>
     </div>
    ) : null}

      </div>
    </main>
  );
}
