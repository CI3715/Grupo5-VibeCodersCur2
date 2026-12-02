import { invoke } from '@tauri-apps/api/core';
import { listarCategorias, type Categoria, type ErrorCampo } from './categoriasService';

export type EstadoPresupuesto = 'en_orden' | 'cerca' | 'excedido' | 'sin_calcular';

export interface PresupuestoItem {
  categoria_id: string;
  categoria: string;
  limite: string;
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

const FORZAR_SIMULACION = true;

function usarTauri(): boolean {
  if (FORZAR_SIMULACION) return false;
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function esperar(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

interface PresupuestoConfigMock {
  categoria_id: string;
  nombre_respaldo: string;
  limite: string;
  umbral: number;
  desde_mes: string;
}

// 11 registros de ejemplo para probar la vista en cuadrícula con distintos estados
let presupuestosMock: PresupuestoConfigMock[] = [
  { categoria_id: 'cat-alimentacion', nombre_respaldo: 'Alimentación', limite: '60000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-transporte', nombre_respaldo: 'Transporte', limite: '15000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-salud', nombre_respaldo: 'Salud', limite: '25000.00', umbral: 85, desde_mes: '2026-10' },
  { categoria_id: 'cat-servicios', nombre_respaldo: 'Servicios del Hogar', limite: '12000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-educacion', nombre_respaldo: 'Educación', limite: '30000.00', umbral: 75, desde_mes: '2026-10' },
  { categoria_id: 'cat-entretenimiento', nombre_respaldo: 'Entretenimiento', limite: '10000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-ropa', nombre_respaldo: 'Ropa y Calzado', limite: '18000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-hogar', nombre_respaldo: 'Mantenimiento Hogar', limite: '20000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-mascotas', nombre_respaldo: 'Mascotas', limite: '8000.00', umbral: 80, desde_mes: '2026-10' },
  { categoria_id: 'cat-suscripciones', nombre_respaldo: 'Suscripciones', limite: '5000.00', umbral: 90, desde_mes: '2026-10' },
  { categoria_id: 'cat-regalos', nombre_respaldo: 'Regalos', limite: '9000.00', umbral: 80, desde_mes: '2026-10' },
];

const escenariosSimulados: Record<
  string,
  { gastado: string | null; porcentaje: number | null; estado: EstadoPresupuesto; excedido?: string; tasa_faltante?: string }
> = {
  'cat-alimentacion': { gastado: '60610.00', porcentaje: 101, estado: 'excedido', excedido: '610.00' },
  'cat-transporte': { gastado: '12750.00', porcentaje: 85, estado: 'cerca' },
  'cat-salud': { gastado: null, porcentaje: null, estado: 'sin_calcular', tasa_faltante: '1 USD → VES (15/11/2026)' },
  'cat-servicios': { gastado: '6000.00', porcentaje: 50, estado: 'en_orden' },
  'cat-educacion': { gastado: '15000.00', porcentaje: 50, estado: 'en_orden' },
  'cat-entretenimiento': { gastado: '11200.00', porcentaje: 112, estado: 'excedido', excedido: '1200.00' },
  'cat-ropa': { gastado: '3600.00', porcentaje: 20, estado: 'en_orden' },
  'cat-hogar': { gastado: '16400.00', porcentaje: 82, estado: 'cerca' },
  'cat-mascotas': { gastado: '3200.00', porcentaje: 40, estado: 'en_orden' },
  'cat-suscripciones': { gastado: '4500.00', porcentaje: 90, estado: 'cerca' },
  'cat-regalos': { gastado: '900.00', porcentaje: 10, estado: 'en_orden' },
};

function calcularItemSimulado(
  cfg: PresupuestoConfigMock,
  cat: Categoria | undefined,
  mes: string
): PresupuestoItem {
  const nombreCat = cat?.nombre ?? cfg.nombre_respaldo;

  // En diciembre simulamos tasa faltante en Alimentación para probar ese borde
  if (cfg.categoria_id === 'cat-alimentacion' && mes === '2026-12') {
    return {
      categoria_id: cfg.categoria_id,
      categoria: nombreCat,
      limite: cfg.limite,
      umbral: cfg.umbral,
      gastado: null,
      porcentaje: null,
      estado: 'sin_calcular',
      tasa_faltante: '1 USD → VES (01/12/2026)',
    };
  }

  const escenario = escenariosSimulados[cfg.categoria_id];
  if (escenario) {
    return {
      categoria_id: cfg.categoria_id,
      categoria: nombreCat,
      limite: cfg.limite,
      umbral: cfg.umbral,
      ...escenario,
    };
  }

  // Cualquier categoría nueva creada desde el modal arranca en 0%
  return {
    categoria_id: cfg.categoria_id,
    categoria: nombreCat,
    limite: cfg.limite,
    umbral: cfg.umbral,
    gastado: '0.00',
    porcentaje: 0,
    estado: 'en_orden',
  };
}

export async function listarPresupuestos(mes: string): Promise<PresupuestoItem[]> {
  if (!usarTauri()) {
    await esperar(200);
    const cats = await listarCategorias(true);
    const mapaCats = new Map(cats.map((c) => [c.id, c]));
    return presupuestosMock
      .filter((p) => p.desde_mes <= mes)
      .map((p) => calcularItemSimulado(p, mapaCats.get(p.categoria_id), mes));
  }
  return await invoke<PresupuestoItem[]>('listar_presupuestos', { mes });
}

export async function definirPresupuesto(params: DefinirPresupuestoRequest): Promise<void> {
  if (!usarTauri()) {
    await esperar(200);
    const cats = await listarCategorias(true);
    const cat = cats.find((c) => c.id === params.categoria_id);

    if (!cat) {
      throw { campo: 'categoria_id', mensaje: 'Selecciona una categoría.' } satisfies ErrorCampo;
    }
    if (cat.tipo !== 'gasto') {
      throw {
        campo: 'categoria_id',
        mensaje: 'Solo se puede definir presupuesto sobre categorías de gasto.',
      } satisfies ErrorCampo;
    }

    const limpioLimite = params.limite.trim().replace(',', '.');
    const numLimite = Number(limpioLimite);
    if (!limpioLimite || Number.isNaN(numLimite) || numLimite <= 0) {
      throw { campo: 'limite', mensaje: 'El límite debe ser un monto mayor que cero.' } satisfies ErrorCampo;
    }

    if (!Number.isInteger(params.umbral) || params.umbral < 1 || params.umbral > 99) {
      throw {
        campo: 'umbral',
        mensaje: 'El umbral debe estar entre 1 y 99.',
      } satisfies ErrorCampo;
    }

    const idx = presupuestosMock.findIndex((p) => p.categoria_id === params.categoria_id);
    const nuevo: PresupuestoConfigMock = {
      categoria_id: params.categoria_id,
      nombre_respaldo: cat.nombre,
      limite: numLimite.toFixed(2),
      umbral: params.umbral,
      desde_mes: '2026-10',
    };

    if (idx >= 0) {
      presupuestosMock[idx] = nuevo;
    } else {
      presupuestosMock = [...presupuestosMock, nuevo];
    }
    return;
  }

  return await invoke<void>('definir_presupuesto', { ...params });
}

export async function quitarPresupuesto(categoria_id: string): Promise<void> {
  if (!usarTauri()) {
    await esperar(200);
    presupuestosMock = presupuestosMock.filter((p) => p.categoria_id !== categoria_id);
    return;
  }
  return await invoke<void>('quitar_presupuesto', { categoria_id });
}
