import { PingResponse } from '../types/ping';

export async function verificarConexion(): Promise<PingResponse> {
  const inicio = performance.now();

  // Si estamos en entorno web normal (Modo Simulación)
  if (typeof window === 'undefined' || !(window as any).__TAURI_INTERNALS__) {
    await new Promise((resolve) => setTimeout(resolve, 800)); // Simula retardo de red

    // --- SIMULACIÓN DE ERROR DE CONEXIÓN ---
    const simularError = true; 

    if (simularError) {
      throw new Error('No se pudo establecer comunicación con el servidor backend (ERR_CONNECTION_REFUSED)');
    }

    const fin = performance.now();
    return {
      estado: 'ok',
      mensaje: 'Servidor Cuentas Claras activo (Modo Simulación)',
      version: '0.1.0',
      timestamp: new Date().toISOString(),
      latencia_ms: Math.round(fin - inicio),
    };
  }

  // Llamada real con Tauri
  const tauriApi = await eval(`import('@tauri-apps/api/core')`);
  return await tauriApi.invoke<PingResponse>('ping_servidor');
}
