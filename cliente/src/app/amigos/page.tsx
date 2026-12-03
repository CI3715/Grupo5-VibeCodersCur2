'use client';

import { useState, useEffect } from 'react';
import { useRouter } from 'next/navigation';
import { 
  estadoSesion, 
  cerrarSesion, 
  DatosUsuario 
} from '../../services/authService';
import {
  UsuarioSocial,
  SolicitudAmistadRecibida,
  buscarUsuario,
  invitarAmigo,
  responderAmistad,
  listarAmistades,
  eliminarAmistad
} from '../../services/socialService';
import Link from 'next/link';

export default function AmigosPage() {
  const router = useRouter();
  const [cargando, setCargando] = useState(true);
  const [sinConexion, setSinConexion] = useState(false);
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);

  // Estados de navegación y menú hamburguesa
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

  // Estados de sesión
  const [sesionActiva, setSesionActiva] = useState(false);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);

  // Estados de datos de Amigos
  const [terminoBusqueda, setTerminoBusqueda] = useState('');
  const [resultadoBusqueda, setResultadoBusqueda] = useState<UsuarioSocial | null>(null);
  const [buscando, setBuscando] = useState(false);
  const [avisoBusqueda, setAvisoBusqueda] = useState<string | null>(null);

  const [amigos, setAmigos] = useState<UsuarioSocial[]>([]);
  const [solicitudesRecibidas, setSolicitudesRecibidas] = useState<SolicitudAmistadRecibida[]>([]);
  const [solicitudesEnviadas, setSolicitudesEnviadas] = useState<UsuarioSocial[]>([]);
  const [aviso, setAviso] = useState<string | null>(null);

  const limpiarEstadoLocal = () => {
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    setAmigos([]);
    setSolicitudesRecibidas([]);
    setSolicitudesEnviadas([]);
  };

  // Entrega 5: vencida: true llega una sola vez -> redirige con el aviso exacto
  const redirigirPorSesionVencida = () => {
    limpiarEstadoLocal();
    localStorage.setItem('aviso_sesion', 'Tu sesión venció, inicia sesión de nuevo');
    router.push('/login');
  };

  // Cierre de sesión manual
  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Ignorar si ya estaba cerrada
    }
    limpiarEstadoLocal();
    router.push('/login');
  };

  // Maneja errores del contrato Tauri: { sin_conexion: true } o { campo?, mensaje }
  // Si la sesión venció durante una acción, consulta estadoSesion() para disparar el aviso exacto
  const manejarErrorContrato = async (err: any, setterMensaje?: (msg: string) => void) => {
    if (err?.sin_conexion) {
      setSinConexion(true);
      return;
    }

    try {
      const sesionActual = await estadoSesion();
      if (sesionActual.vencida) {
        redirigirPorSesionVencida();
        return;
      }
      if (!sesionActual.activa) {
        limpiarEstadoLocal();
        return;
      }
    } catch {
      // Si estadoSesion también falla por red, lo manejamos abajo
    }

    if (err?.mensaje) {
      if (setterMensaje) {
        setterMensaje(err.mensaje);
      } else {
        setErrorGeneral(err.mensaje);
      }
    }
  };

  const cargarDatosSociales = async () => {
    try {
      const res = await listarAmistades();
      setAmigos(res.amigos);
      setSolicitudesRecibidas(res.solicitudes_recibidas);
      setSolicitudesEnviadas(res.solicitudes_enviadas);
    } catch (err: any) {
      await manejarErrorContrato(err);
    }
  };

  useEffect(() => {
    const inicializar = async () => {
      setCargando(true);
      setSinConexion(false);
      setErrorGeneral(null);

      try {
        const estadoSesionActual = await estadoSesion();

        // Entrega 5: Si el token expiró, avisar y mandar a /login
        if (estadoSesionActual.vencida) {
          redirigirPorSesionVencida();
          return;
        }

        // Entrega 6: Sin sesión -> no redirige a la fuerza; muestra invitación a iniciar sesión
        if (!estadoSesionActual.activa) {
          setSesionActiva(false);
          setUsuario(null);
          return;
        }

        setSesionActiva(true);
        setUsuario(estadoSesionActual.usuario);
        await cargarDatosSociales();
      } catch (err: any) {
        if (err?.sin_conexion) {
          setSinConexion(true);
        } else if (err?.mensaje) {
          setErrorGeneral(err.mensaje);
        }
      } finally {
        setCargando(false);
      }
    };
    inicializar();
  }, [router]);

  // Buscador exacto por nombre_usuario
  const handleBuscarAmigo = async (e: React.FormEvent) => {
    e.preventDefault();
    setAvisoBusqueda(null);
    setResultadoBusqueda(null);
    setSinConexion(false);

    const termino = terminoBusqueda.trim();
    if (!termino) return;

    setBuscando(true);
    try {
      const usuarioEncontrado = await buscarUsuario(termino);
      setResultadoBusqueda(usuarioEncontrado);
    } catch (err: any) {
      await manejarErrorContrato(err, setAvisoBusqueda);
    } finally {
      setBuscando(false);
    }
  };

  const handleEnviarSolicitud = async (amigo: UsuarioSocial) => {
    setSinConexion(false);
    try {
      await invitarAmigo(amigo.nombre_usuario);
      setResultadoBusqueda(null);
      setTerminoBusqueda('');
      setAviso(`Solicitud de amistad enviada a ${amigo.nombre_visible}.`);
      await cargarDatosSociales();
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    }
  };

  const handleAceptarSolicitud = async (sol: SolicitudAmistadRecibida) => {
    setSinConexion(false);
    try {
      await responderAmistad(sol.id, true);
      setAviso(`Ahora eres amigo de ${sol.usuario.nombre_visible}.`);
      await cargarDatosSociales();
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    }
  };

  const handleRechazarSolicitud = async (idSolicitud: string) => {
    setSinConexion(false);
    try {
      await responderAmistad(idSolicitud, false);
      setAviso('Solicitud rechazada.');
      await cargarDatosSociales();
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    }
  };

  const handleEliminarAmigo = async (idAmigo: string) => {
    setSinConexion(false);
    try {
      await eliminarAmistad(idAmigo);
      setAviso('Amigo eliminado de tu lista.');
      await cargarDatosSociales();
    } catch (err: any) {
      await manejarErrorContrato(err, setAviso);
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-4xl w-full flex flex-col space-y-4">
        
        {/* Encabezado Principal con Menú Hamburguesa */}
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
                      <div className="block pl-8 pr-4 py-2 text-sm font-medium text-slate-400 bg-slate-50 select-none">
                        Amigos
                      </div>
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

            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Amigos</h1>
          </div>
        </div>

        {/* Aviso si llega sin_conexion: true */}
        {sinConexion && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm mb-4 text-center">
            No hay conexión con el servidor.
          </div>
        )}

        {aviso && (
          <div className="bg-emerald-50 border border-emerald-200 text-emerald-800 p-3 rounded-xl text-sm mb-4 shadow-sm flex justify-between items-center">
            <span>{aviso}</span>
            <button onClick={() => setAviso(null)} className="font-bold cursor-pointer">✕</button>
          </div>
        )}

        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm mb-4 text-center">
            {errorGeneral}
          </div>
        )}

        {cargando ? (
          <div className="text-center py-12 text-slate-400 animate-pulse text-lg">Cargando sección de amigos...</div>
        ) : !sesionActiva ? (
          /* Entrega 6: Sin sesión, invitar a iniciar sesión */
          <div className="bg-white border border-slate-200 rounded-2xl p-8 shadow-sm text-center max-w-md mx-auto w-full my-6">
            <h2 className="text-xl font-bold text-slate-900 mb-2">Inicia sesión para ver tus amigos</h2>
            <p className="text-sm text-slate-500 mb-6">
              Para buscar usuarios, enviar solicitudes y gestionar tus amistades necesitas tener una sesión activa.
            </p>
            <div className="flex flex-col sm:flex-row gap-3 justify-center">
              <Link
                href="/login"
                className="bg-blue-600 hover:bg-blue-500 text-white font-medium px-5 py-2.5 rounded-xl text-sm transition shadow-sm"
              >
                Iniciar sesión
              </Link>
              <Link
                href="/registro"
                className="bg-slate-100 hover:bg-slate-200 text-slate-700 font-medium px-5 py-2.5 rounded-xl text-sm transition"
              >
                Crear cuenta
              </Link>
            </div>
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-12 gap-4 items-stretch">
            
            {/* Columna Izquierda: Buscador + Solicitudes Recibidas + Solicitudes Enviadas */}
            <div className="md:col-span-6 flex flex-col space-y-4">
              
              {/* Buscador exacto de Amigos (sin correo) */}
              <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm">
                <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Buscar Amigo
                </h2>
                <form onSubmit={handleBuscarAmigo} className="flex gap-2">
                  <input
                    type="text"
                    value={terminoBusqueda}
                    onChange={(e) => setTerminoBusqueda(e.target.value)}
                    placeholder="Nombre de usuario exacto..."
                    className="flex-1 bg-slate-50 border border-slate-300 rounded-xl px-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500 focus:bg-white transition"
                  />
                  <button
                    type="submit"
                    disabled={buscando}
                    className="bg-blue-600 hover:bg-blue-500 text-white font-medium px-4 py-2 rounded-xl text-sm transition shadow-sm cursor-pointer disabled:opacity-50"
                  >
                    {buscando ? 'Buscando...' : 'Buscar'}
                  </button>
                </form>

                {avisoBusqueda && (
                  <p className="text-xs text-rose-600 mt-2 font-medium">{avisoBusqueda}</p>
                )}

                {resultadoBusqueda && (
                  <div className="mt-4 p-3 bg-slate-50 border border-slate-200 rounded-xl flex justify-between items-center">
                    <div>
                      <p className="font-semibold text-slate-900 text-sm">
                        {resultadoBusqueda.nombre_visible} <span className="text-xs text-slate-400">(@{resultadoBusqueda.nombre_usuario})</span>
                      </p>
                    </div>
                    <button
                      onClick={() => handleEnviarSolicitud(resultadoBusqueda)}
                      className="bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium px-3 py-1.5 rounded-lg transition shadow-sm cursor-pointer"
                    >
                      Enviar solicitud
                    </button>
                  </div>
                )}
              </div>

              {/* Solicitudes Recibidas */}
              <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm flex flex-col">
                <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Solicitudes de Amistad Recibidas 
                </h2>
                {solicitudesRecibidas.length === 0 ? (
                  <p className="text-xs text-slate-400">No tienes solicitudes pendientes.</p>
                ) : (
                  <div className="max-h-40 overflow-y-auto pr-2 space-y-3">
                    {solicitudesRecibidas.map((sol) => (
                      <div key={sol.id} className="flex justify-between items-center p-3 bg-slate-50 rounded-xl border border-slate-100">
                        <div>
                          <p className="font-semibold text-sm text-slate-900">
                            {sol.usuario?.nombre_visible} <span className="text-xs text-slate-400">(@{sol.usuario?.nombre_usuario})</span>
                          </p>
                        </div>
                        <div className="flex gap-2">
                          <button
                            onClick={() => handleAceptarSolicitud(sol)}
                            className="bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-medium px-3 py-1.5 rounded-lg transition cursor-pointer"
                          >
                            Aceptar
                          </button>
                          <button
                            onClick={() => handleRechazarSolicitud(sol.id)}
                            className="bg-rose-100 hover:bg-rose-200 text-rose-700 text-xs font-medium px-3 py-1.5 rounded-lg transition cursor-pointer"
                          >
                            Rechazar
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Solicitudes Enviadas */}
              <div className="bg-white border border-slate-200 rounded-2xl p-5 shadow-sm flex flex-col">
                <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Solicitudes Enviadas 
                </h2>
                {solicitudesEnviadas.length === 0 ? (
                  <p className="text-xs text-slate-400">No has enviado solicitudes recientes.</p>
                ) : (
                  <div className="max-h-36 overflow-y-auto pr-2 space-y-2">
                    {solicitudesEnviadas.map((env) => (
                      <div key={env.id} className="flex justify-between items-center p-2.5 bg-slate-50 rounded-xl border border-slate-100 text-sm">
                        <div>
                          <span className="font-medium text-slate-700">{env?.nombre_visible}</span>
                          <span className="text-xs text-slate-400 ml-1">(@{env?.nombre_usuario})</span>
                        </div>
                        <span className="text-xs text-amber-600 bg-amber-50 border border-amber-200 px-2 py-0.5 rounded-md font-medium">
                          Pendiente
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>

            </div>

            {/* Columna Derecha: Tarjeta de Mis Amigos */}
            <div className="md:col-span-6 flex flex-col">
              <div className="bg-white border border-slate-200 text-slate-900 rounded-2xl p-5 shadow-sm flex flex-col h-full">
                
                <h2 className="text-xs font-bold uppercase tracking-wider text-slate-900 mb-3">
                  Mis Amigos ({amigos.length})
                </h2>

                {amigos.length === 0 ? (
                  <p className="text-xs text-slate-400">Aún no tienes amigos agregados.</p>
                ) : (
                  <div className="max-h-[380px] overflow-y-auto pr-2 space-y-3">
                    {amigos.map((amigo) => (
                      <div key={amigo.id} className="flex justify-between items-center p-3 bg-slate-50 rounded-xl border border-slate-100">
                        <div>
                          <p className="font-semibold text-sm text-slate-900">
                            {amigo?.nombre_visible} <span className="text-slate-600 font-medium">(@{amigo?.nombre_usuario})</span>
                          </p>
                        </div>
                        <button
                          onClick={() => handleEliminarAmigo(amigo.id)}
                          className="bg-rose-100 hover:bg-rose-200 text-rose-700 text-xs font-medium px-3 py-1.5 rounded-lg transition cursor-pointer"
                        >
                        
                        
                          Eliminar
                        </button>
                      </div>
                    ))}
                  </div>
                )}

              </div>
            </div>

          </div>
        )}

      </div>
    </main>
  );
}
