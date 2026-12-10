'use client';

import { useState, useEffect } from 'react';
import { iniciarSesion } from '../../services/authService';
import { useRouter } from 'next/navigation';
import Link from 'next/link';
import CaracterContraseñaConRetraso from '../../components/caracterContraseñaConRetraso';

type ErrorLogin = { sin_conexion?: boolean; campo?: string; mensaje?: string };

export default function LoginPage() {
  const router = useRouter();
  const [correo, setCorreo] = useState('');
  const [contrasena, setContrasena] = useState('');
  
  const [errorGeneral, setErrorGeneral] = useState<string | null>(null);
  const [errorCorreo, setErrorCorreo] = useState<string | null>(null);
  const [errorContrasena, setErrorContrasena] = useState<string | null>(null);
  const [cargando, setCargando] = useState(false);
  const [avisoSesionExpirada, setAvisoSesionExpirada] = useState<string | null>(null);

  // Leer si el usuario fue redirigido por sesión expirada
  useEffect(() => {
    const aviso = localStorage.getItem('aviso_sesion');
    if (aviso) {
      localStorage.removeItem('aviso_sesion');
      queueMicrotask(() => setAvisoSesionExpirada(aviso));
    }
  }, []);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErrorGeneral(null);
    setErrorCorreo(null);
    setErrorContrasena(null);
    setCargando(true);

    try {
      await iniciarSesion({ correo, contrasena });
      // Redirigir a cuentas al iniciar sesión con éxito
      router.push('/');
    } catch (err: unknown) {
      const error = err as ErrorLogin;
      if (error?.sin_conexion) {
        setErrorGeneral('No hay conexión con el servidor.');
      } else if (error?.campo === 'correo') {
        setErrorCorreo(error.mensaje ?? null);
      } else if (error?.campo === 'contrasena') {
        setErrorContrasena(error.mensaje ?? null);
      } else {
        setErrorGeneral(error?.mensaje || 'Correo o contraseña incorrectos.');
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

        <h1 className="text-3xl font-bold text-slate-900 mb-6">Iniciar Sesión</h1>

        {/* Banner de sesión expirada */}
        {avisoSesionExpirada && (
          <div className="bg-amber-50 border border-amber-200 text-amber-800 p-3 rounded-xl text-sm mb-4 text-center">
            {avisoSesionExpirada}
          </div>
        )}

        {errorGeneral && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-3 rounded-xl text-sm mb-4 text-center">
            {errorGeneral}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          {/* Campo de Correo con Ícono de Carta/Sobre */}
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
                type="email"
                value={correo}
                onChange={(e) => setCorreo(e.target.value)}
                required
                placeholder="ejemplo@correo.com"
                className="w-full bg-slate-50 border border-slate-300 rounded-xl pl-10 pr-3 py-2 text-sm text-slate-900 focus:outline-none focus:border-blue-500"
              />
            </div>
            {errorCorreo && <p className="text-xs text-rose-600 mt-1">{errorCorreo}</p>}
          </div>

          {/* Campo de Contraseña con retraso */}
          <CaracterContraseñaConRetraso
            id="contrasena"
            etiqueta="Contraseña"
            valor={contrasena}
            onChange={(e) => setContrasena(e.target.value)}
            error={errorContrasena || undefined}
            placeholder="••••••••••"
          />

          <button
            type="submit"
            disabled={cargando}
            className="w-full bg-blue-600 hover:bg-blue-500 text-white font-medium py-2.5 rounded-xl transition shadow-sm shadow-blue-500/20 cursor-pointer"
          >
            {cargando ? 'Iniciando sesión...' : 'Entrar'}
          </button>
        </form>

        <p className="text-center text-sm text-slate-500 mt-6">
          ¿No tienes una cuenta?{' '}
          <Link href="/registro" prefetch={false} className="text-blue-600 font-semibold">
            Regístrate aquí
          </Link>
        </p>
      </div>
    </main>
  );
}
