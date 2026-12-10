'use client';

import { useState } from 'react';
import { registrarUsuario } from '../../services/authService';
import { useRouter } from 'next/navigation';
import Link from 'next/link';
import CaracterContraseñaConRetraso from '../../components/caracterContraseñaConRetraso';

type ErrorRegistro = { sin_conexion?: boolean; campo?: string; mensaje?: string };

export default function RegistroPage() {
  const router = useRouter();
  const [nombreUsuario, setNombreUsuario] = useState('');
  const [nombreVisible, setNombreVisible] = useState('');
  const [correo, setCorreo] = useState('');
  const [contrasena, setContrasena] = useState('');

  const [erroresCampo, setErroresCampo] = useState<{ [key: string]: string }>({});
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);
  const [sinConexion, setSinConexion] = useState(false);
  const [cargando, setCargando] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErroresCampo({});
    setErrorGeneral(null);
    setSinConexion(false);
    setCargando(true);

    try {
      await registrarUsuario({
        nombre_usuario: nombreUsuario,
        nombre_visible: nombreVisible,
        correo,
        contrasena,
      });
      // POST /usuarios responde 201 sin token; llevamos al usuario a iniciar sesión
      router.push('/login');
    } catch (err: unknown) {
      const error = err as ErrorRegistro;
      // Respetamos estrictamente el contrato de errores Tauri:
      // { sin_conexion: true } o { campo?, mensaje }
      if (error?.sin_conexion) {
        setSinConexion(true);
      } else if (error?.campo && error?.mensaje) {
        setErroresCampo({ [error.campo]: error.mensaje });
      } else if (error?.mensaje) {
        setErrorGeneral(error.mensaje);
      }
    } finally {
      setCargando(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 flex items-center justify-center p-6">
      <div className="bg-white p-8 rounded-2xl shadow-sm border border-slate-200 max-w-md w-full relative">
        
        {/* Botón para volver al inicio / Mis Cuentas */}
        <Link 
          href="/" 
          prefetch={false}
          className="inline-flex items-center text-xs font-semibold text-slate-500 hover:text-slate-800 mb-4 transition cursor-pointer"
        >
          Volver a Mis Cuentas
        </Link>

        <h1 className="text-3xl font-bold text-slate-900 mb-6">Crear Cuenta</h1>

        {/* Aviso si llega sin_conexion: true */}
        {sinConexion && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4 text-center">
            No hay conexión con el servidor.
          </div>
        )}

        {/* Error General si llega { mensaje } sin campo */}
        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4 text-center">
            {errorGeneral}
          </div>
        )}

        <form onSubmit={handleSubmit} noValidate className="space-y-4">
          
          {/* Nombre de usuario */}
          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Nombre de usuario</label>
            <div className="relative flex items-center">
              <svg
                className="w-5 h-5 text-slate-400 absolute left-3 pointer-events-none"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
                xmlns="http://www.w3.org/2000/svg"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z"
                />
              </svg>
              <input
                type="text"
                value={nombreUsuario}
                onChange={(e) => setNombreUsuario(e.target.value)}
                placeholder="luisP123"
                className="w-full bg-slate-50 border border-slate-300 rounded-xl pl-10 pr-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
              />
            </div>
            {erroresCampo.nombre_usuario && <p className="text-xs text-rose-600 mt-1">{erroresCampo.nombre_usuario}</p>}
          </div>

          {/* Nombre visible */}
          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Nombre visible</label>
            <div className="relative flex items-center">
              <svg
                className="w-5 h-5 text-slate-400 absolute left-3 pointer-events-none"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
                xmlns="http://www.w3.org/2000/svg"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M10 6H5a2 2 0 00-2 2v9a2 2 0 002 2h14a2 2 0 002-2V8a2 2 0 00-2-2h-5m-4 0V5a2 2 0 114 0v1m-4 0a2 2 0 104 0m-5 8a2 2 0 100-4 2 2 0 000 4zm0 0c1.306 0 2.417.835 2.83 2M9 14a3 3 0 00-3 3h6a3 3 0 00-3-3z"
                />
              </svg>
              <input
                type="text"
                value={nombreVisible}
                onChange={(e) => setNombreVisible(e.target.value)}
                placeholder="Luis Perez"
                className="w-full bg-slate-50 border border-slate-300 rounded-xl pl-10 pr-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
              />
            </div>
            {erroresCampo.nombre_visible && <p className="text-xs text-rose-600 mt-1">{erroresCampo.nombre_visible}</p>}
          </div>

          {/* Correo electrónico */}
          <div>
            <label className="block text-xs font-medium text-slate-500 mb-1">Correo electrónico</label>
            <div className="relative flex items-center">
              <svg
                className="w-5 h-5 text-slate-400 absolute left-3 pointer-events-none"
                fill="none"
                stroke="currentColor"
                viewBox="0 0 24 24"
                xmlns="http://www.w3.org/2000/svg"
              >
                <path
                  strokeLinecap="round"
                  strokeLinejoin="round"
                  strokeWidth="2"
                  d="M3 8l7.89 5.26a2 2 0 002.22 0L21 8M5 19h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"
                />
              </svg>
              <input
                type="text"
                value={correo}
                onChange={(e) => setCorreo(e.target.value)}
                placeholder="luis123@correo.com"
                className="w-full bg-slate-50 border border-slate-300 rounded-xl pl-10 pr-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
              />
            </div>
            {erroresCampo.correo && <p className="text-xs text-rose-600 mt-1">{erroresCampo.correo}</p>}
          </div>

          {/* Contraseña con retraso */}
          <CaracterContraseñaConRetraso
            id="contrasena"
            etiqueta="Contraseña"
            valor={contrasena}
            onChange={(e) => setContrasena(e.target.value)}
            error={erroresCampo.contrasena}
            placeholder="••••••••••"
          />

          <button
            type="submit"
            disabled={cargando}
            className="w-full bg-blue-600 hover:bg-blue-500 text-white font-medium py-2.5 rounded-xl transition shadow-sm shadow-blue-500/20 cursor-pointer"
          >
            {cargando ? 'Registrando...' : 'Registrarse'}
          </button>
        </form>

        <p className="text-center text-sm text-slate-500 mt-6">
          ¿Ya tienes una cuenta?{' '}
          <Link href="/login" prefetch={false} className="text-blue-600 font-semibold hover:text-blue-800 transition">
            Inicia sesión
          </Link>
        </p>
      </div>
    </main>
  );
}
