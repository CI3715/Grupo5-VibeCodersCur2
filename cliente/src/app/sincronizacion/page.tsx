'use client';

import { useState, useEffect, useCallback } from 'react';
import Link from 'next/link';
import {
  estadoSesion,
  cerrarSesion,
  DatosUsuario,
} from '../../services/authService';
import {
  estadoSincronizacionLibro,
  configurarSincronizacionLibro,
  sincronizarLibro,
  formatearErrorLibro,
  TipoDestinoSincronizacion,
  EstadoSincronizacionLibroResponse,
  SincronizarLibroResponse,
} from '../../services/exporImporService';
import CaracterContraseñaConRetraso from '../../components/caracterContraseñaConRetraso';

export default function SincronizacionPage() {
  // Menú hamburguesa y sesión (autónoma, sin bloquear sincronización)
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(true);
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Estado actual de sincronización
  const [cargandoEstado, setCargandoEstado] = useState(true);
  const [estadoSync, setEstadoSync] =
    useState<EstadoSincronizacionLibroResponse | null>(null);

  // Formulario de configuración
  const [tipoDestino, setTipoDestino] =
    useState<TipoDestinoSincronizacion>('carpeta');
  const [destino, setDestino] = useState('');
  const [credenciales, setCredenciales] = useState('');
  const [frase, setFrase] = useState('');
  const [guardandoConfig, setGuardandoConfig] = useState(false);
  const [mensajeConfigOk, setMensajeConfigOk] = useState<string | null>(null);

  // Ejecución de sincronización
  const [sincronizando, setSincronizando] = useState(false);
  const [resultadoSync, setResultadoSync] =
    useState<SincronizarLibroResponse | null>(null);

  // Mensajes de error
  const [errorValidacion, setErrorValidacion] = useState<string | null>(null);
  const [errorContrato, setErrorContrato] = useState<string | null>(null);

  useEffect(() => {
    let activo = true;

    async function cargarSesion() {
      try {
        const sesion = await estadoSesion();
        if (!activo) return;
        if (sesion.vencida) {
          setSesionActiva(false);
          setUsuario(null);
        } else {
          setSesionActiva(sesion.activa);
          setUsuario(sesion.usuario);
        }
      } catch {
        if (!activo) return;
        setSesionActiva(false);
        setUsuario(null);
      }
    }

    cargarSesion();
    return () => {
      activo = false;
    };
  }, []);

  const cargarEstadoSincronizacion = useCallback(async () => {
    setCargandoEstado(true);
    try {
      const estado = await estadoSincronizacionLibro();
      setEstadoSync(estado);
      if (estado.tipo) setTipoDestino(estado.tipo);
      if (estado.destino) setDestino(estado.destino);
    } catch (err: any) {
      setErrorContrato(formatearErrorLibro(err));
    } finally {
      setCargandoEstado(false);
    }
  }, []);

  useEffect(() => {
    cargarEstadoSincronizacion();
  }, [cargarEstadoSincronizacion]);

  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Ignorar si no hay sesión o el servidor no responde
    }
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    setSubnivelRespaldoAbierto(false);
  };

  const handleGuardarConfiguracion = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorValidacion(null);
    setErrorContrato(null);
    setMensajeConfigOk(null);

    if (!destino.trim()) {
      setErrorValidacion(
        tipoDestino === 'git'
          ? 'Debes indicar la URL o ruta del repositorio Git.'
          : 'Debes indicar la ruta de la carpeta de sincronización.'
      );
      return;
    }

    if (!frase.trim()) {
      setErrorValidacion(
        'Debes indicar la frase de cifrado para proteger los lotes sincronizados.'
      );
      return;
    }

    setGuardandoConfig(true);
    try {
      await configurarSincronizacionLibro({
        tipo: tipoDestino,
        destino: destino.trim(),
        credenciales: credenciales.trim() || undefined,
        frase,
      });
      setCredenciales('');
      setFrase('');
      setMensajeConfigOk('Configuración de sincronización guardada.');
      await cargarEstadoSincronizacion();
    } catch (err: any) {
      setErrorContrato(formatearErrorLibro(err));
    } finally {
      setGuardandoConfig(false);
    }
  };

  const handleSincronizarAhora = async () => {
    setErrorContrato(null);
    setResultadoSync(null);
    setSincronizando(true);

    try {
      const resp = await sincronizarLibro();
      setResultadoSync(resp);
      setEstadoSync((prev) =>
        prev
          ? {
              ...prev,
              configurada: true,
              ultima_sincronizacion:
                resp.ultima_sincronizacion ?? prev.ultima_sincronizacion,
            }
          : prev
      );
    } catch (err: any) {
      setErrorContrato(formatearErrorLibro(err));
    } finally {
      setSincronizando(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-4">
        {/* Encabezado Principal con Menú Hamburguesa */}
        <div className="flex justify-between items-center mb-2 shrink-0">
          <div className="flex items-center gap-3 relative">
            <div>
              <button
                onClick={() => {
                  setMenuAbierto(!menuAbierto);
                  if (menuAbierto) {
                    setSubnivelSocialAbierto(false);
                  }
                }}
                aria-label="Menú de navegación"
                className="text-slate-700 hover:text-slate-900 text-2xl font-bold p-1 transition cursor-pointer flex items-center justify-center leading-none focus:outline-none"
              >
                ☰
              </button>

              {menuAbierto && (
                <div className="absolute left-0 mt-2 w-64 bg-white border border-slate-200 rounded-xl shadow-lg py-1 z-50">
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
                  <Link
                    href="/presupuestos"
                    onClick={() => setMenuAbierto(false)}
                    className="block px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition"
                  >
                    Presupuestos
                  </Link>

                  {/* Sección Social */}
                  <button
                    onClick={() => setSubnivelSocialAbierto(!subnivelSocialAbierto)}
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                  >
                    <span>Social</span>
                    <span
                      className={`text-xs text-slate-400 shrink-0 transform transition-transform ${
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
                    onClick={() =>
                      setSubnivelRespaldoAbierto(!subnivelRespaldoAbierto)
                    }
                    className="w-full text-left px-4 py-2.5 text-sm font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer flex justify-between items-center gap-2"
                  >
                    <span className="leading-snug">
                      Sincronización y copia de seguridad personal
                    </span>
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
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Exportar libro
                      </Link>
                      <Link
                        href="/importar"
                        onClick={() => setMenuAbierto(false)}
                        className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-600 bg-white hover:text-slate-900 hover:bg-slate-50 transition"
                      >
                        Importar una copia
                      </Link>
                      <div className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                        Sincronización entre dispositivos
                      </div>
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
              <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">
                Sincronización entre dispositivos
              </h1>
            </div>
          </div>
        </div>

        {/* Mensaje de error del contrato */}
        {errorContrato && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm shadow-sm flex justify-between items-center">
            <span>{errorContrato}</span>
            <button
              onClick={() => setErrorContrato(null)}
              className="font-bold cursor-pointer ml-3"
            >
              ✕
            </button>
          </div>
        )}

        {/* Confirmación al guardar configuración */}
        {mensajeConfigOk && (
          <div className="bg-emerald-50 border border-emerald-200 text-emerald-800 p-4 rounded-xl text-sm shadow-sm flex justify-between items-center">
            <span>{mensajeConfigOk}</span>
            <button
              onClick={() => setMensajeConfigOk(null)}
              className="font-bold cursor-pointer ml-3"
            >
              ✕
            </button>
          </div>
        )}

        {/* Informe de última ejecución de sincronización */}
        {resultadoSync && (
          <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-4">
            <div className="flex items-start justify-between gap-3">
              <div>
                <h2 className="text-xs font-bold uppercase tracking-wider text-emerald-700 mb-1">
                  Sincronización completada
                </h2>
                {resultadoSync.ultima_sincronizacion && (
                  <p className="text-xs text-slate-500">
                    Última sincronización:{' '}
                    <span className="font-medium text-slate-700">
                      {resultadoSync.ultima_sincronizacion}
                    </span>
                  </p>
                )}
              </div>
              <button
                onClick={() => setResultadoSync(null)}
                className="text-xs text-rose-500 hover:text-rose-700 p-2 rounded-xl hover:bg-rose-100/60 text-lg transition cursor-pointer"
              >
                ✕
              </button>
            </div>

            <div className="grid grid-cols-3 gap-3">
              <div className="bg-white border border-emerald-200  shadow-xs rounded-xl p-3">
                <span className="text-xs font-medium text-emerald-700 block">
                  Eventos enviados
                </span>
                <span className="text-xl font-extrabold text-emerald-800">
                  {resultadoSync.enviados}
                </span>
              </div>
              <div className="bg-white border border-emerald-200  shadow-xs rounded-xl p-3">
                <span className="text-xs font-medium text-emerald-700 block">
                  Eventos recibidos
                </span>
                <span className="text-xl font-extrabold text-emerald-800">
                  {resultadoSync.recibidos}
                </span>
              </div>
              <div className="bg-white border border-rose-200 shadow-xs rounded-xl p-3">
                <span className="text-xs font-medium text-rose-700 block">
                  Rechazados
                </span>
                <span className="text-xl font-extrabold text-rose-800">
                  {resultadoSync.rechazados.length}
                </span>
              </div>
            </div>

            {resultadoSync.rechazados.length > 0 && (
              <div className="bg-amber-50 border border-amber-200 text-amber-900 rounded-xl p-3.5 space-y-2 text-xs">
                <p className="font-bold">
                  Eventos rechazados durante la sincronización:
                </p>
                <div className="space-y-1.5">
                  {resultadoSync.rechazados.map((item) => (
                    <div
                      key={item.id}
                      className="bg-white border border-amber-200/80 rounded-lg px-3 py-2 flex justify-between items-center gap-3 text-slate-800"
                    >
                      <span className="font-mono text-[11px] font-semibold text-slate-700">
                        {item.id}
                      </span>
                      <span className="text-slate-600 text-right">
                        {item.motivo}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}

        {/* Contenido principal */}
        <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-start">
          {/* Columna Izquierda: Configurar destino */}
          <div className="md:col-span-7 bg-white border border-slate-200 rounded-2xl p-5 shadow-sm">
            <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-4">
              Configurar destino de sincronización
            </h2>

            <form onSubmit={handleGuardarConfiguracion} className="space-y-4">
              {/* Tipo de destino: Carpeta o Git */}
              <div className="bg-slate-50 border border-slate-200 rounded-xl p-3.5 space-y-2.5">
                <span className="text-xs font-bold uppercase tracking-wider text-slate-900 block">
                  Tipo de destino
                </span>

                <label className="flex items-start gap-2.5 cursor-pointer">
                  <input
                    type="radio"
                    name="tipoDestino"
                    checked={tipoDestino === 'carpeta'}
                    onChange={() => {
                      setTipoDestino('carpeta');
                      setCredenciales('');
                      setErrorValidacion(null);
                    }}
                    className="mt-1 cursor-pointer accent-blue-600"
                  />
                  <div>
                    <span className="text-sm font-semibold text-slate-900 block">
                      Carpeta local o compartida
                    </span>
                    <span className="text-xs text-slate-500">
                      Sincroniza lotes del libro en una carpeta controlada por ti.
                    </span>
                  </div>
                </label>

                <label className="flex items-start gap-2.5 cursor-pointer pt-1 border-t border-slate-200/80">
                  <input
                    type="radio"
                    name="tipoDestino"
                    checked={tipoDestino === 'git'}
                    onChange={() => {
                      setTipoDestino('git');
                      setCredenciales(''); //para empezar limpio
                      setErrorValidacion(null);
                    }}
                    className="mt-1 cursor-pointer accent-blue-600"
                  />
                  <div>
                    <span className="text-sm font-semibold text-slate-900 block">
                      Repositorio Git
                    </span>
                    <span className="text-xs text-slate-500">
                      Envía y recibe cambios del libro mediante un repositorio Git.
                    </span>
                  </div>
                </label>
              </div>

              {/* Destino (ruta o URL) */}
              <div>
                <label
                  htmlFor="destino-sync"
                  className="block text-xs font-medium text-slate-600 mb-1"
                >
                  {tipoDestino === 'git'
                    ? 'URL o ruta del repositorio Git'
                    : 'Ruta de la carpeta'}
                </label>
                <input
                  id="destino-sync"
                  type="text"
                  value={destino}
                  onChange={(e) => {
                    setDestino(e.target.value);
                    setErrorValidacion(null);
                  }}
                  placeholder={
                    tipoDestino === 'git'
                      ? 'https://github.com/usuario/libro-respaldo.git'
                      : '/ruta/carpeta-sincronizacion'
                  }
                  className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500 focus:bg-white transition"
                />
              </div>

              {/* Credenciales opcionales (útil para Git) */}
              {tipoDestino === 'git' && (
                <div>
                  <label
                    htmlFor="credenciales-sync"
                    className="block text-xs font-medium text-slate-600 mb-1"
                  >
                    Credenciales o token de acceso (opcional)
                  </label>
                  <input
                    id="credenciales-sync"
                    type="password"
                    value={credenciales}
                    onChange={(e) => setCredenciales(e.target.value)}
                    placeholder="Token o clave de acceso del repositorio"
                    className="w-full bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500 focus:bg-white transition"
                  />
                </div>
              )}

              {/* Frase de cifrado */}
              <div className="space-y-2.5 bg-slate-50 border border-slate-100 rounded-xl p-3.5">
                <div className="bg-amber-50 border border-amber-200 text-amber-900 rounded-xl p-3 text-xs leading-relaxed">
                  <span className="font-bold block mb-0.5">
                    Importante
                  </span>
                  Todos los dispositivos que sincronicen este libro deben usar la{' '}
                  <span className="font-bold">misma frase</span> para cifrar y
                  descifrar los lotes.
                </div>

                <CaracterContraseñaConRetraso
                  id="frase-sincronizacion"
                  etiqueta="Frase de sincronización"
                  valor={frase}
                  required
                  placeholder="Ingresa la frase de cifrado"
                  className="bg-white py-2"
                  onChange={(e) => {
                    setFrase(e.target.value);
                    setErrorValidacion(null);
                  }}
                />
              </div>

              {errorValidacion && (
                <div className="bg-rose-50 border border-rose-200 text-rose-700 px-3.5 py-2.5 rounded-xl text-xs font-medium">
                  {errorValidacion}
                </div>
              )}

              <div className="pt-1 flex justify-end">
                <button
                  type="submit"
                  disabled={guardandoConfig}
                  className="bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white font-medium px-4 py-2.5 rounded-xl text-sm transition shadow-sm cursor-pointer"
                >
                  {guardandoConfig ? 'Guardando...' : 'Guardar configuración'}
                </button>
              </div>
            </form>
          </div>

          {/* Columna Derecha: Estado actual y acción de sincronizar */}
          <div className="md:col-span-5 flex flex-col space-y-4">
            <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-4">
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Estado de sincronización
              </h2>

              {cargandoEstado ? (
                <p className="text-xs text-slate-500">
                  Consultando estado...
                </p>
              ) : (
                <div className="bg-slate-50 border border-slate-200 rounded-xl p-3.5 space-y-2 text-xs">
                  <div className="flex justify-between items-center">
                    <span className="text-slate-500 font-medium">Estado:</span>
                    <span
                      className={`font-bold ${
                        estadoSync?.configurada
                          ? 'text-emerald-700'
                          : 'text-slate-600'
                      }`}
                    >
                      {estadoSync?.configurada
                        ? 'Configurada'
                        : 'Sin configurar'}
                    </span>
                  </div>

                  {estadoSync?.tipo && (
                    <div className="flex justify-between items-center">
                      <span className="text-slate-500 font-medium">Tipo:</span>
                      <span className="font-semibold text-slate-800 uppercase">
                        {estadoSync.tipo}
                      </span>
                    </div>
                  )}

                  {estadoSync?.destino && (
                    <div>
                      <span className="text-slate-500 font-medium block">
                        Destino:
                      </span>
                      <span className="font-semibold text-slate-800 break-all">
                        {estadoSync.destino}
                      </span>
                    </div>
                  )}

                  <div className="pt-1 border-t border-slate-200/80 flex justify-between items-center gap-2">
                    <span className="text-slate-500 font-medium">
                      Última sync:
                    </span>
                    <span className="font-semibold text-slate-800 text-right">
                      {estadoSync?.ultima_sincronizacion || 'Nunca'}
                    </span>
                  </div>
                </div>
              )}

              <button
                type="button"
                onClick={handleSincronizarAhora}
                disabled={sincronizando}
                className="w-full bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white font-medium py-2.5 px-4 rounded-xl text-sm transition shadow-sm cursor-pointer"
              >
                {sincronizando ? 'Sincronizando...' : 'Sincronizar ahora'}
              </button>
            </div>

            <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm space-y-2">
              <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900">
                Alcance de la sincronización
              </h2>
              <p className="text-xs text-slate-600 leading-relaxed">
                Solo viajan eventos del libro hacia el destino que controlas. No
                se envían tokens de sesión, credenciales ni frases.
              </p>
            </div>
          </div>
        </div>
      </div>
    </main>
  );
}
