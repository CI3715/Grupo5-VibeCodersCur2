import { invoke } from '@tauri-apps/api/core';

export interface EstadoSincronizacion {
  ultima_sincronizacion: string | null;
  pendientes: number;
  en_cola: number;
}

export interface PendienteAplicar {
  origen_id: string;
  grupo_id: string;
  datos: {
    grupo_nombre?: string;
    gasto_id?: string;
    concepto: string;
    fecha: string;
    moneda: string;
    monto: string | number;
    con_residuo?: boolean;
  };
  llegada?: string;
}

export interface ItemColaGasto {
  orden: number;
  clave_idempotencia: string;
  grupo_id: string;
  cuerpo: {
    concepto: string;
    monto: string | number;
    fecha: string;
    pagador?: string;
    regla?: string;
  };
  estado: 'pendiente' | 'rechazado';
  motivo_rechazo?: string | null;
  creado_en?: string;
  actualizado_en?: string;
}

export interface ResultadoSincronizar {
  aplicados: number;
  pendientes: number;
  ignorados: number;
  ultima_sincronizacion: string | null;
  enviados: number;
  rechazados: number;
}

export async function obtenerCuentaGrupo(grupoId: string): Promise<string> {
  const res = await invoke<string | null>('obtener_cuenta_grupo', {
    grupo_id: grupoId,
  });
  return res ?? '';
}

export async function elegirCuentaDeGrupo(
  grupoId: string,
  cuentaId: string,
  monedaGrupo: string,
): Promise<void> {
  await invoke('elegir_cuenta_grupo', {
    grupo_id: grupoId,
    moneda_grupo: monedaGrupo,
    cuenta_id: cuentaId,
  });
}

export async function obtenerEstadoSincronizacion(): Promise<EstadoSincronizacion> {
  return await invoke<EstadoSincronizacion>('estado_sincronizacion');
}

export async function ejecutarSincronizar(): Promise<ResultadoSincronizar> {
  return await invoke<ResultadoSincronizar>('sincronizar');
}

export async function listarPendientesAplicar(): Promise<PendienteAplicar[]> {
  return await invoke<PendienteAplicar[]>('listar_pendientes');
}

export async function listarColaGastos(): Promise<ItemColaGasto[]> {
  return await invoke<ItemColaGasto[]>('listar_cola');
}

export async function reiniciarCursorDemo(): Promise<void> {
  await invoke('reiniciar_cursor');
}
