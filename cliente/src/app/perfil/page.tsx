'use client';

import { useState, useEffect, useCallback } from 'react';
import { estadoSesion, DatosUsuario } from '../../services/authService';
import { useRouter } from 'next/navigation';
import MenuNavegacion from '../../components/MenuNavegacion';

type ErrorPerfil = { sin_conexion?: boolean; mensaje?: string };

export default function PerfilPage() {
  const router = useRouter();
  const [cargando, setCargando] = useState(true);
  const [usuario, setUsuario] = useState<DatosUsuario | null>(null);
  const [sinConexion, setSinConexion] = useState(false);
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);

  // Redirección cuando estado_sesion() devuelve vencida: true (llega una sola vez)
  const redirigirPorSesionVencida = useCallback(() => {
    setUsuario(null);
    localStorage.setItem('aviso_sesion', 'Tu sesión venció, inicia sesión de nuevo');
    router.push('/login');
  }, [router]);

  // Cierre de sesión desde el menú
  const alCerrarSesion = () => {
    setUsuario(null);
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
        setUsuario(sesion.usuario);
      } catch (err: unknown) {
        const error = err as ErrorPerfil;
        // Solo manejamos los errores definidos en el contrato Tauri:
        // { sin_conexion: true } o { campo?, mensaje }
        if (error?.sin_conexion) {
          setSinConexion(true);
        } else if (error?.mensaje) {
          setErrorGeneral(error.mensaje);
        }
      } finally {
        setCargando(false);
      }
    }
    cargar();
  }, [router, redirigirPorSesionVencida]);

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
            <MenuNavegacion onSesionCerrada={alCerrarSesion} />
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
