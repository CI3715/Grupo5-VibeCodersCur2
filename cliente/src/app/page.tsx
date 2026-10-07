'use client';

import { useState } from 'react';
import { PingResponse } from '@/types/ping';
import { verificarConexion } from '@/services/pingService';

export default function Home() {
  const [cargando, setCargando] = useState(false);
  const [conectado, setConectado] = useState<boolean | null>(null);
  const [datos, setDatos] = useState<PingResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleVerificarConexion = async () => {
    // Al presionar el botón, se eliminan los resultados anteriores
    setDatos(null);
    setConectado(null);
    setError(null);
    setCargando(true);

    try {
      const res = await verificarConexion();
      setDatos(res);
      setConectado(true);
    } catch (err: any) {
      setConectado(false);
      setError(err?.message || 'Error al conectar con el servidor');
    } finally {
      setCargando(false);
    }
  };

  return (
    <main className="min-h-screen bg-slate-900 text-white flex flex-col items-center justify-center p-6">
      <div className="bg-slate-800 border border-slate-700 rounded-xl p-8 max-w-md w-full shadow-lg flex flex-col items-center justify-center text-center">

        {/* Estado durante la carga o tras completar */}
        {cargando && (
          <div className="w-full flex justify-center mb-6">
            <span className="text-xl font-bold tracking-wide text-amber-400 animate-pulse">
              Probando conexión...
            </span>
          </div>
        )}

        {!cargando && conectado !== null && (
          <div className="w-full flex justify-center mb-6">
            <span
              className={`text-xl font-bold tracking-wide transition-colors duration-300 ${
                conectado ? 'text-emerald-400' : 'text-rose-400'
              }`}
            >
              {conectado ? 'Conectado' : 'Desconectado'}
            </span>
          </div>
        )}

        {/* Botón de Verificación Centrado (Se oculta durante la carga) */}
        {!cargando && (
          <button
            onClick={handleVerificarConexion}
            className="w-full font-medium py-3 rounded-lg transition duration-200 bg-blue-600 hover:bg-blue-500 text-white shadow-lg shadow-blue-900/20"
          >
            Verificar conexión con el servidor
          </button>
        )}

        {/* Resultados del Ping */}
        {datos && (
          <div className="w-full space-y-3 bg-slate-900 p-4 rounded-lg border border-slate-700 text-sm text-left mt-6">
            <div className="flex justify-between">
              <span className="text-slate-400">Estado:</span>
              <span className="text-emerald-400 font-semibold">{datos.estado}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-slate-400">Mensaje:</span>
              <span className="text-slate-200">{datos.mensaje}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-slate-400">Versión:</span>
              <span className="text-slate-200">{datos.version}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-slate-400">Timestamp:</span>
              <span className="text-slate-200">{datos.timestamp}</span>
            </div>
            {datos.latencia_ms !== undefined && (
              <div className="flex justify-between border-t border-slate-800 pt-2 mt-2">
                <span className="text-slate-400">Latencia:</span>
                <span className="text-amber-400 font-medium">
                  {datos.latencia_ms} ms
                </span>
              </div>
            )}
          </div>
        )}

        {/* Muestra de Error */}
        {error && (
          <div className="w-full bg-rose-950/50 border border-rose-500/50 text-rose-200 p-4 rounded-lg text-sm text-center mt-6">
            {error}
          </div>
        )}
      </div>
    </main>
  );
}
