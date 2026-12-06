'use client';

import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useEffect, useState } from 'react';
import MenuNavegacion from '../../components/MenuNavegacion';
import { versionApp, type VersionApp } from '../../services/informesService';
import type { PingResponse } from '../../types/ping';

const REPOSITORIO = 'https://github.com/CI3715/Grupo5-VibeCodersCur2';

const PLATAFORMAS: Record<string, string> = {
  windows: 'Windows',
  linux: 'Linux',
  android: 'Android',
  macos: 'macOS',
  ios: 'iOS',
};

type EstadoConexion =
  | { tipo: 'sin_probar' }
  | { tipo: 'probando' }
  | { tipo: 'ok'; latencia: number }
  | { tipo: 'error'; mensaje: string };

export default function AcercaPage() {
  const [info, setInfo] = useState<VersionApp | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [conexion, setConexion] = useState<EstadoConexion>({ tipo: 'sin_probar' });
  const [errorEnlace, setErrorEnlace] = useState<string | null>(null);

  useEffect(() => {
    versionApp()
      .then(setInfo)
      .catch(() => setError('No se pudo leer la versión de la app.'));
  }, []);

  const urlRelease = info ? `${REPOSITORIO}/releases/tag/v${info.version}` : `${REPOSITORIO}/releases`;

  const abrirRelease = async () => {
    setErrorEnlace(null);
    try {
      await openUrl(urlRelease);
    } catch {
      setErrorEnlace(`No se pudo abrir el navegador. La dirección es ${urlRelease}`);
    }
  };

  const probarConexion = async () => {
    setConexion({ tipo: 'probando' });
    try {
      const respuesta = await invoke<PingResponse>('ping_servidor');
      setConexion({ tipo: 'ok', latencia: respuesta.latencia_ms ?? 0 });
    } catch (e) {
      setConexion({ tipo: 'error', mensaje: String(e) });
    }
  };

  return (
    <main className="min-h-screen bg-slate-100 text-slate-800 p-4 sm:p-6 md:p-10">
      <div className="max-w-xl mx-auto space-y-5">
        <div className="flex items-center gap-3">
          <MenuNavegacion />
          <h1 className="text-3xl font-bold tracking-tight text-slate-900 mt-1">Acerca de</h1>
        </div>

        {error && (
          <div className="bg-rose-50 border border-rose-200 text-rose-700 p-4 rounded-xl text-sm">
            {error}
          </div>
        )}

        <section className="bg-white border border-slate-200 rounded-2xl shadow-sm p-5 space-y-4">
          <div>
            <h2 className="text-lg font-semibold text-slate-900">Cuentas Claras</h2>
            <p className="text-sm text-slate-500">Grupo 5, VibeCoders</p>
          </div>

          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
            <dt className="text-slate-500">Versión</dt>
            <dd className="font-medium text-slate-900">{info ? info.version : '…'}</dd>
            <dt className="text-slate-500">Plataforma</dt>
            <dd className="font-medium text-slate-900">
              {info ? (PLATAFORMAS[info.plataforma] ?? info.plataforma) : '…'}
            </dd>
            <dt className="text-slate-500">Servidor</dt>
            <dd className="font-medium text-slate-900 break-all">{info ? info.servidor : '…'}</dd>
          </dl>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={abrirRelease}
              className="px-4 py-2 rounded-lg bg-slate-900 text-white text-sm font-medium hover:bg-slate-700 transition cursor-pointer"
            >
              Ver esta versión en GitHub
            </button>
            <button
              type="button"
              onClick={probarConexion}
              disabled={conexion.tipo === 'probando'}
              className="px-4 py-2 rounded-lg border border-slate-300 bg-white text-slate-700 text-sm font-medium hover:bg-slate-50 transition cursor-pointer disabled:opacity-60 disabled:cursor-wait"
            >
              {conexion.tipo === 'probando' ? 'Probando…' : 'Probar conexión con el servidor'}
            </button>
          </div>

          {errorEnlace && <p className="text-sm text-rose-700 break-all">{errorEnlace}</p>}

          {conexion.tipo === 'probando' && (
            <p className="text-sm text-slate-500">
              Si el servidor estaba dormido puede tardar cerca de un minuto en despertar.
            </p>
          )}
          {conexion.tipo === 'ok' && (
            <p className="text-sm text-emerald-700">
              El servidor respondió en {conexion.latencia.toLocaleString('es-VE')} ms.
            </p>
          )}
          {conexion.tipo === 'error' && (
            <p className="text-sm text-rose-700 break-words">{conexion.mensaje}</p>
          )}
        </section>

        <p className="text-xs text-slate-500">
          Tus cuentas, movimientos y tasas se guardan solo en este dispositivo. Al servidor
          solo van tu usuario, tus amistades y los gastos de grupo.
        </p>
      </div>
    </main>
  );
}
