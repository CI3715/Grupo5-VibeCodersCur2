'use client';

import { useState, useEffect } from 'react';
import { estadoSesion, cerrarSesion, DatosUsuario } from '../../services/authService';
import Link from 'next/link';
import { useRouter } from 'next/navigation';

export default function PerfilPage() {
  const router = useRouter();
  const [cargando, setCargando] = useState(true);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [sesionActiva, setSesionActiva] = useState(false);
  const [sinConexion, setSinConexion] = useState(false);
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);
  
  const [menuAbierto, setMenuAbierto] = useState(false);
  const [subnivelSocialAbierto, setSubnivelSocialAbierto] = useState(false);
  const [subnivelRespaldoAbierto, setSubnivelRespaldoAbierto] = useState(false);

  // Redirección cuando estado_sesion() devuelve vencida: true (llega una sola vez)
  const redirigirPorSesionVencida = () => {
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    localStorage.setItem('aviso_sesion', 'Tu sesión venció, inicia sesión de nuevo');
    router.push('/login');
  };

  // Cierre de sesión manual al pulsar "Cerrar sesión"
  const handleCerrarSesionManual = async () => {
    try {
      await cerrarSesion();
    } catch {
      // Si falla al cerrar, igual limpiamos el estado local
    }
    setSesionActiva(false);
    setUsuario(null);
    setMenuAbierto(false);
    setSubnivelSocialAbierto(false);
    router.push('/login');
  };

  useEffect(() => {
    async function cargar() {
      setSinConexion(false);
      setErrorGeneral(null);

      try {
        const sesion = await estadoSesion();

        // 1. Sesión vencida (viene en la respuesta normal de estado_sesion)
        if (sesion.vencida) {
          redirigirPorSesionVencida();
          return;
        }

        // 2. Sin sesión activa
        if (!sesion.activa) {
          router.push('/login');
          return;
        }

        // 3. Sesión activa válida
        setSesionActiva(sesion.activa);
        setUsuario(sesion.usuario);
      } catch (err: any) {
        // Solo manejamos los errores definidos en el contrato Tauri:
        // { sin_conexion: true } o { campo?, mensaje }
        if (err?.sin_conexion) {
          setSinConexion(true);
        } else if (err?.mensaje) {
          setErrorGeneral(err.mensaje);
        }
      } finally {
        setCargando(false);
      }
    }
    cargar();
  }, [router]);

  if (cargando) {
    return (
      <main className="min-h-screen bg-slate-100 flex items-center justify-center text-slate-400 text-lg">
        <span className="animate-pulse">Cargando perfil...</span>
      </main>
    );
  }

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-6 md:p-10 flex flex-col items-center">
      <div className="max-w-md w-full flex flex-col">
        
        <div className="flex justify-between items-center mb-6 gap-4 shrink-0 px-1 -ml-2">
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
                      <div className="px-4 py-2.5 text-sm font-medium text-blue-600 bg-slate-50/50 border-b border-slate-100 truncate">
                        {usuario?.nombre_visible || usuario?.nombre_usuario || 'Usuario'}
                      </div>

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


            <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Mi Perfil</h1>
          </div>
        </div>

        {/* Aviso si llega sin_conexion: true */}
        {sinConexion && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4 text-center">
            No hay conexión con el servidor.
          </div>
        )}

        {/* Mensaje de error si llega { mensaje } */}
        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4 text-center">
            {errorGeneral}
          </div>
        )}

        {/* Tarjeta con los datos detallados del usuario */}
        <div className="bg-white border border-slate-200/80 rounded-2xl p-6 shadow-sm flex flex-col items-center text-center mb-6 w-full">
          <div className="w-40 h-40 rounded-full bg-blue-100 text-blue-600 flex items-center justify-center mb-4 shadow-inner">
            <svg 
              xmlns="http://www.w3.org/2000/svg" 
              viewBox="0 0 24 24" 
              fill="none" 
              stroke="currentColor" 
              strokeWidth="1.75" 
              strokeLinecap="round" 
              strokeLinejoin="round" 
              className="w-24 h-24"
            >
              <path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"></path>
              <circle cx="12" cy="7" r="4"></circle>
            </svg>
          </div>
          
          <h2 className="text-2xl font-bold text-slate-900 mb-6">
            {usuario?.nombre_visible || 'Usuario'}
          </h2>

          <div className="w-full bg-slate-50 rounded-xl p-2.5 border border-slate-100 text-sm text-slate-700 space-y-1.5 text-left mb-6">
            <div className="flex justify-between items-center border-b border-slate-200/60 pb-1.5">
              <span className="font-medium text-slate-500">Nombre de usuario:</span>
              <span className="font-semibold text-slate-900">{usuario?.nombre_usuario || 'No especificado'}</span>
            </div>
            <div className="flex justify-between items-center border-b border-slate-200/60 pb-1.5">
              <span className="font-medium text-slate-500">Nombre visible:</span>
              <span className="font-semibold text-slate-900">{usuario?.nombre_visible || 'No especificado'}</span>
            </div>
            <div className="flex justify-between items-center py-0.5">
              <span className="font-medium text-slate-500">Correo registrado:</span>
              <span className="font-semibold text-slate-900">{usuario?.correo || 'No especificado'}</span>
            </div>
          </div>

        
        </div>

      </div>
    </main>
  );
}
