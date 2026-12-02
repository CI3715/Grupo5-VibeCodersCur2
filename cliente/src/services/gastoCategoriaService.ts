import { invoke } from '@tauri-apps/api/core';
import type { EstadoPresupuesto } from './presupuestosService';

export interface SubcategoriaGastoItem {
  categoria_id: string;
  categoria: string;
  total: string;
  limite?: string;
  estado?: EstadoPresupuesto;
  archivada?: boolean;
}

export interface GastoCategoriaItem {
  categoria_id: string;
  categoria: string;
  total: string;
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

const FORZAR_SIMULACION = false;

function usarTauri(): boolean {
  if (FORZAR_SIMULACION) return false;
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function esperar(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

const gastosSimuladosMock: GastoCategoriaItem[] = [
  {
    categoria_id: 'cat-alimentacion',
    categoria: 'Alimentación',
    total: '60610.00',
    limite: '60000.00',
    estado: 'excedido',
    subcategorias: [
      {
        categoria_id: 'sub-supermercado',
        categoria: 'Supermercado',
        total: '45200.00',
        limite: '45000.00',
        estado: 'excedido',
      },
      {
        categoria_id: 'sub-restaurantes',
        categoria: 'Restaurantes y cafés',
        total: '15410.00',
        limite: '20000.00',
        estado: 'en_orden',
      },
    ],
  },
  {
    categoria_id: 'cat-transporte',
    categoria: 'Transporte',
    total: '12750.00',
    limite: '15000.00',
    estado: 'cerca',
    subcategorias: [
      {
        categoria_id: 'sub-gasolina',
        categoria: 'Gasolina',
        total: '8500.00',
      },
      {
        categoria_id: 'sub-taxi',
        categoria: 'Taxi / Traslados',
        total: '4250.00',
      },
    ],
  },
  {
    categoria_id: 'cat-servicios',
    categoria: 'Servicios del Hogar',
    total: '6000.00',
    limite: '12000.00',
    estado: 'en_orden',
    subcategorias: [
      {
        categoria_id: 'sub-internet',
        categoria: 'Internet y telefonía',
        total: '4200.00',
      },
      {
        categoria_id: 'sub-electricidad',
        categoria: 'Electricidad',
        total: '1800.00',
      },
    ],
  },
  {
    categoria_id: 'cat-salud',
    categoria: 'Salud',
    total: '9800.00',
    limite: '25000.00',
    estado: 'sin_calcular',
    subcategorias: [],
  },
  {
    categoria_id: 'cat-viajes-antigua',
    categoria: 'Viajes (Archivada)',
    total: '4500.00',
    archivada: true,
    subcategorias: [],
  },
];

export async function consultarGastoPorCategoria(
  params: ConsultaGastoCategoriaParams
): Promise<GastoCategoriaItem[]> {
  if (!usarTauri()) {
    await esperar(200);
    if (params.desde > params.hasta) {
      throw { campo: 'desde', mensaje: 'La fecha inicial no puede ser mayor que la fecha final.' };
    }
    // Si filtra por cuenta específica en modo simulación, escalamos ligeramente los montos para notar el cambio
    if (params.cuenta_id) {
      return gastosSimuladosMock.slice(0, 3).map((item) => ({
        ...item,
        total: (Number(item.total) * 0.6).toFixed(2),
        subcategorias: item.subcategorias.map((sub) => ({
          ...sub,
          total: (Number(sub.total) * 0.6).toFixed(2),
        })),
      }));
    }
    return gastosSimuladosMock;
  }

  return await invoke<GastoCategoriaItem[]>('gasto_por_categoria', {
    desde: params.desde,
    hasta: params.hasta,
    cuenta_id: params.cuenta_id || null,
  });
}
