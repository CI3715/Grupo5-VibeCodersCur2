import { invoke } from '@tauri-apps/api/core';
import type { EstadoPresupuesto } from './presupuestosService';

export interface SubcategoriaGastoItem {
  categoria_id: string;
  categoria: string;
  /** En moneda base; null si falta una tasa (ver tasa_faltante). */
  total: string | null;
  moneda: string;
  tasa_faltante?: string;
  limite?: string;
  estado?: EstadoPresupuesto;
  archivada?: boolean;
}

export interface GastoCategoriaItem {
  categoria_id: string;
  categoria: string;
  /** En moneda base; null si falta una tasa (ver tasa_faltante). */
  total: string | null;
  moneda: string;
  tasa_faltante?: string;
  limite?: string;
  estado?: EstadoPresupuesto;
  archivada?: boolean;
  subcategorias: SubcategoriaGastoItem[];
}

export interface ConsultaGastoCategoriaParams {
  desde: string; // "YYYY-MM-DD"
  hasta: string; // "YYYY-MM-DD"
  cuenta_id?: string | null;
}

export async function consultarGastoPorCategoria(
  params: ConsultaGastoCategoriaParams
): Promise<GastoCategoriaItem[]> {
  return await invoke<GastoCategoriaItem[]>('gasto_por_categoria', {
    desde: params.desde,
    hasta: params.hasta,
    cuenta_id: params.cuenta_id || null,
  });
}
