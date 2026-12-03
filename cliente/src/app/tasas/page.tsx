'use client';

import { useEffect, useState } from 'react';
import Link from 'next/link';
import {
  cambiarMonedaBase,
  formatearFecha,
  formatearValor,
  listarMonedas,
  listarTasas,
  obtenerMonedaBase,
  registrarTasa,
  separarPar,
  type HistorialPar,
  type MonedaCatalogo,
  type TasaHistorial,
} from '../../services/cambioService';
import { aErrorCampo } from '../../services/movimientosService';
import { estadoSesion, cerrarSesion, DatosUsuario } from '../../services/authService';
import { fechaDeHoy } from '../../utils/montos';
import { Campo, ErrorGeneral, claseControl } from '../../components/formulario';
import FormularioMoneda from '../../components/FormularioMoneda';
import DialogoEliminarTasa from '../../components/DialogoEliminarTasa';

const CAMPOS_TASA = ['origen', 'destino', 'valor', 'fecha', 'fuente'];

const claseTarjeta = 'bg-white border border-slate-200 rounded-2xl p-5 shadow-sm';

export default function PantallaTasas() {
  const [monedas, setMonedas] = useState<MonedaCatalogo[]>([]);
  const [pares, setPares] = useState<HistorialPar[]>([]);
  const [base, setBase] = useState('USD');
  const [cargando, setCargando] = useState(true);
  const [errorCarga, setErrorCarga] = useState<string>();

  // Estados de autenticación y sesión (independientes de los datos locales)
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [avisoSesionVencida, setAvisoSesionVencida] = useState<string | null>(null);
  
  // Menú hamburguesa
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);
  
  // Formulario de tasa
  const [origen, setOrigen] = useState('USD');
  const [destino, setDestino] = useState('VES');
  const [valor, setValor] = useState('');
  const [fecha, setFecha] = useState(fechaDeHoy());
  const [fuente, setFuente] = useState('');
  const [erroresTasa, setErroresTasa] = useState<Record<string, string>>({});
  const [enviandoTasa, setEnviandoTasa] = useState(false);
  const [avisoTasa, setAvisoTasa] = useState<string>();

  // Moneda base
  const [errorBase, setErrorBase] = useState<string>();
  const [avisoBase, setAvisoBase] = useState<string>();

  // Modales
  const [creandoMoneda, setCreandoMoneda] = useState(false);
  const [eliminando, setEliminando] = useState<{ par: string; tasa: TasaHistorial } | null>(null);

  // Carga inicial: datos locales autónomos + verificación de sesión separada
  useEffect(() => {
    Promise.all([listarMonedas(), listarTasas(), obtenerMonedaBase()])
      .then(([listaMonedas, listaPares, monedaBase]) => {
        setMonedas(listaMonedas);
        setPares(listaPares);
        setBase(monedaBase);
      })
      .catch((err) => setErrorCarga(aErrorCampo(err).mensaje))
      .finally(() => setCargando(false));

    estadoSesion()
      .then((estadoSesionActual) => {
        if (estadoSesionActual.vencida) {
          setSesionActiva(false);
          setUsuario(null);
          setAvisoSesionVencida('Tu sesión venció, inicia sesión de nuevo');
        } else {
          setSesionActiva(estadoSesionActual.activa);
          setUsuario(estadoSesionActual.usuario);
        }
      })
      .catch(() => {
        setSesionActiva(false);
        setUsuario(null);
      });
  }, []);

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

  const handleRegistrarTasa = async (e: React.FormEvent) => {
    e.preventDefault();
    setErroresTasa({});
    setAvisoTasa(undefined);
    setEnviandoTasa(true);
    try {
      const tasa = await registrarTasa({ origen, destino, valor: valor.trim(), fecha, fuente: fuente.trim() });
      setValor('');
      setFuente('');
      setAvisoTasa(`Registrada: 1 ${tasa.origen} = ${formatearValor(tasa.valor)} ${tasa.destino}.`);
      setPares(await listarTasas());
    } catch (err) {
      const { campo, mensaje } = aErrorCampo(err);
      setErroresTasa({ [CAMPOS_TASA.includes(campo) ? campo : 'general']: mensaje });
    } finally {
      setEnviandoTasa(false);
    }
  };

  const handleCambiarBase = async (codigo: string) => {
    setErrorBase(undefined);
    setAvisoBase(undefined);
    try {
      setBase(await cambiarMonedaBase(codigo));
      setAvisoBase('El patrimonio consolidado ahora se expresa en esta moneda.');
    } catch (err) {
      setErrorBase(aErrorCampo(err).mensaje);
    }
  };

  const intercambiar = () => {
    setOrigen(destino);
    setDestino(origen);
  };

  const opcionesMoneda = monedas.map((m) => (
    <option key={m.codigo} value={m.codigo}>
      {m.codigo} · {m.nombre}
    </option>
  ));

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-2xl w-full space-y-4">
        
        {/* Encabezado con Menú Hamburguesa y Título */}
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
                  <Link
                    href="/patrimonio"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Patrimonio
                  </Link>
                  <div className="block px-4 py-2.5 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                    Tasas
                  </div>
                  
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

            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Tasas y monedas</h1>
          </div>
        </div>

        {/* Banner discreto si la sesión expiró (Entrega 5) sin bloquear Tasas */}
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

        <ErrorGeneral mensaje={errorCarga} />

        {cargando ? (
          <div className="text-center py-12 text-slate-400 animate-pulse">Cargando…</div>
        ) : (
          <>
            {/* Moneda base */}
            <section className={claseTarjeta}>
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-1">Moneda base</h2>
              <p className="text-sm text-slate-500 mb-3">
                El total consolidado del patrimonio se expresa en esta moneda.
              </p>
              <Campo etiqueta="Moneda base" error={errorBase} htmlFor="moneda-base">
                <select
                  id="moneda-base"
                  value={base}
                  onChange={(e) => handleCambiarBase(e.target.value)}
                  className={claseControl(errorBase)}
                >
                  {opcionesMoneda}
                </select>
              </Campo>
              {avisoBase && <p className="text-xs text-emerald-700 mt-2 font-medium">{avisoBase}</p>}
            </section>

            {/* Registrar tasa */}
            <section className={claseTarjeta}>
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">Registrar tasa</h2>
              <ErrorGeneral mensaje={erroresTasa.general} />

              <form onSubmit={handleRegistrarTasa} className="space-y-4">
                <div className="grid grid-cols-[1fr_auto_1fr] gap-2 items-end">
                  <Campo etiqueta="De" error={erroresTasa.origen} htmlFor="tasa-origen">
                    <select
                      id="tasa-origen"
                      value={origen}
                      onChange={(e) => setOrigen(e.target.value)}
                      className={claseControl(erroresTasa.origen)}
                    >
                      {opcionesMoneda}
                    </select>
                  </Campo>
                  <button
                    type="button"
                    onClick={intercambiar}
                    aria-label="Intercambiar monedas"
                    title="Intercambiar"
                    className={`px-3 py-2.5 rounded-xl border border-slate-300 bg-slate-50 hover:bg-slate-100 text-slate-600 cursor-pointer ${
                      erroresTasa.origen || erroresTasa.destino ? 'mb-5' : ''
                    }`}
                  >
                    ⇄
                  </button>
                  <Campo etiqueta="A" error={erroresTasa.destino} htmlFor="tasa-destino">
                    <select
                      id="tasa-destino"
                      value={destino}
                      onChange={(e) => setDestino(e.target.value)}
                      className={claseControl(erroresTasa.destino)}
                    >
                      {opcionesMoneda}
                    </select>
                  </Campo>
                </div>

                <Campo etiqueta={`Valor: cuántos ${destino} vale 1 ${origen}`} error={erroresTasa.valor} htmlFor="tasa-valor">
                  <input
                    id="tasa-valor"
                    type="text"
                    inputMode="decimal"
                    value={valor}
                    onChange={(e) => setValor(e.target.value)}
                    placeholder="Ej. 887.00 (hasta 8 decimales)"
                    className={claseControl(erroresTasa.valor)}
                  />
                </Campo>

                <div className="grid grid-cols-2 gap-3">
                  <Campo etiqueta="Fecha" error={erroresTasa.fecha} htmlFor="tasa-fecha">
                    <input
                      id="tasa-fecha"
                      type="date"
                      value={fecha}
                      max={fechaDeHoy()}
                      onChange={(e) => setFecha(e.target.value)}
                      className={claseControl(erroresTasa.fecha)}
                    />
                  </Campo>
                  <Campo etiqueta="Fuente" error={erroresTasa.fuente} htmlFor="tasa-fuente">
                    <input
                      id="tasa-fuente"
                      type="text"
                      value={fuente}
                      onChange={(e) => setFuente(e.target.value)}
                      placeholder="Ej. BCV, Binance"
                      className={claseControl(erroresTasa.fuente)}
                    />
                  </Campo>
                </div>

                <div className="flex items-center justify-between gap-3">
                  <span className="text-xs text-emerald-700 font-medium">{avisoTasa}</span>
                  <button
                    type="submit"
                    disabled={enviandoTasa}
                    className="px-5 py-2 bg-blue-600 hover:bg-blue-500 text-white rounded-xl text-sm font-medium transition shadow-sm shadow-blue-500/20 cursor-pointer disabled:opacity-60 disabled:cursor-wait"
                  >
                    {enviandoTasa ? 'Guardando…' : 'Registrar tasa'}
                  </button>
                </div>
              </form>
            </section>

            {/* Historial por par */}
            <section className={claseTarjeta}>
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">Historial de tasas</h2>
              {pares.length === 0 ? (
                <p className="text-sm text-slate-500">Todavía no hay tasas registradas.</p>
              ) : (
                <div className="space-y-5">
                  {pares.map(({ par, historial }) => {
                    const [de, a] = separarPar(par);
                    return (
                      <div key={par}>
                        <h3 className="font-semibold text-slate-900 mb-2">
                          {de} → {a}
                        </h3>
                        <ul className="divide-y divide-slate-100 border border-slate-100 rounded-xl">
                          {[...historial].reverse().map((tasa) => (
                            <li key={tasa.id} className="flex items-center justify-between gap-3 px-3 py-2 text-sm">
                              <div>
                                <span className="font-semibold text-slate-900">
                                  1 {de} = {formatearValor(tasa.valor)} {a}
                                </span>
                                <span className="block text-xs text-slate-500">
                                  {formatearFecha(tasa.fecha)} · {tasa.fuente}
                                </span>
                              </div>
                              <button
                                type="button"
                                onClick={() => setEliminando({ par, tasa })}
                                className="text-xs font-medium text-rose-600 hover:text-rose-500 px-2 py-1 rounded-lg hover:bg-rose-50 cursor-pointer"
                              >
                                Eliminar
                              </button>
                            </li>
                          ))}
                        </ul>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>

            {/* Monedas */}
            <section className={claseTarjeta}>
              <div className="flex justify-between items-center mb-3">
                <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">Monedas</h2>
                <button
                  type="button"
                  onClick={() => setCreandoMoneda(true)}
                  className="bg-white border border-slate-300 hover:bg-slate-50 text-slate-700 font-medium px-3 py-1.5 rounded-xl text-sm transition shadow-sm cursor-pointer"
                >
                  + Nueva moneda
                </button>
              </div>
              <ul className="divide-y divide-slate-100">
                {monedas.map((m) => (
                  <li key={m.codigo} className="flex justify-between items-center py-2 text-sm">
                    <span>
                      <span className="font-semibold text-slate-900">{m.codigo}</span>{' '}
                      <span className="text-slate-600">
                        {m.nombre} ({m.simbolo}) · {m.decimales} {m.decimales === 1 ? 'decimal' : 'decimales'}
                      </span>
                    </span>
                    <span
                      className={`text-xs font-medium px-2 py-0.5 rounded-full ${
                        m.de_fabrica ? 'bg-slate-100 text-slate-600' : 'bg-blue-50 text-blue-700'
                      }`}
                    >
                      {m.de_fabrica ? 'De fábrica' : 'Propia'}
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          </>
        )}
      </div>

      {creandoMoneda && (
        <FormularioMoneda
          onCerrar={() => setCreandoMoneda(false)}
          onCreada={async () => {
            setCreandoMoneda(false);
            setMonedas(await listarMonedas());
          }}
        />
      )}

      {eliminando && (
        <DialogoEliminarTasa
          par={eliminando.par}
          tasa={eliminando.tasa}
          onCerrar={() => setEliminando(null)}
          onEliminada={async () => {
            setEliminando(null);
            setPares(await listarTasas());
          }}
        />
      )}
    </main>
  );
}
