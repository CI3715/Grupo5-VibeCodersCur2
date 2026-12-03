import { invoke } from '@tauri-apps/api/core';

export type EstadoPresupuesto = 'en_orden' | 'cerca' | 'excedido' | 'sin_calcular';

export interface PresupuestoItem {
  categoria_id: string;
  categoria: string;
  limite: string;
  moneda: string;
  umbral: number;
  gastado: string | null;
  porcentaje: number | null;
  estado: EstadoPresupuesto;
  excedido?: string;
  tasa_faltante?: string;
}

export interface DefinirPresupuestoRequest {
  categoria_id: string;
  limite: string;
  umbral: number;
}

export async function listarPresupuestos(mes: string): Promise<PresupuestoItem[]> {
  return await invoke<PresupuestoItem[]>('listar_presupuestos', { mes });
}

export async function definirPresupuesto(params: DefinirPresupuestoRequest): Promise<void> {
  return await invoke<void>('definir_presupuesto', { ...params });
}

export async function quitarPresupuesto(categoria_id: string): Promise<void> {
  return await invoke<void>('quitar_presupuesto', { categoria_id });
}
