import { invoke } from '@tauri-apps/api/core';

export type TipoMovimiento = 'ingreso' | 'gasto';
export type TipoCategoria = TipoMovimiento;

export interface Categoria {
  id: string;
  nombre: string;
  tipo: TipoCategoria;
  padre_id: string | null;
  archivada: boolean;
  duplicada: boolean;
}

export interface CrearCategoriaRequest {
  nombre: string;
  tipo?: TipoCategoria;
  padre_id?: string | null;
}

export interface RenombrarCategoriaRequest {
  id: string;
  nombre: string;
}

export interface ErrorCampo {
  campo: string;
  mensaje: string;
  ofrecer_archivar?: boolean;
}

export interface SugerenciaCategoria {
  categoria_id: string;
  categoria: string;
  motivo: string;
}

const FORZAR_SIMULACION = false;

function usarTauri(): boolean {
  if (FORZAR_SIMULACION) return false;
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function aErrorCampo(err: unknown): ErrorCampo {
  if (err && typeof err === 'object' && 'mensaje' in err) {
    const e = err as Partial<ErrorCampo>;
    return {
      campo: e.campo || 'general',
      mensaje: e.mensaje || 'Revisa este campo.',
      ofrecer_archivar: e.ofrecer_archivar,
    };
  }
  return { campo: 'general', mensaje: 'Ocurrió un error inesperado. Intenta de nuevo.' };
}

function normalizarTexto(s: string): string {
  return s
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .trim();
}

function esperar(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// --- Simulación para pruebas en navegador ---

let categoriasMock: Categoria[] = [
  { id: 'cat-alimentacion', nombre: 'Alimentación', tipo: 'gasto', padre_id: null, archivada: false, duplicada: false },
  { id: 'cat-mercado', nombre: 'Mercado', tipo: 'gasto', padre_id: 'cat-alimentacion', archivada: false, duplicada: false },
  { id: 'cat-restaurantes', nombre: 'Restaurantes', tipo: 'gasto', padre_id: 'cat-alimentacion', archivada: false, duplicada: false },
  { id: 'cat-delivery', nombre: 'Delivery', tipo: 'gasto', padre_id: 'cat-alimentacion', archivada: false, duplicada: false },
  { id: 'cat-mercado-dup', nombre: 'Mercado', tipo: 'gasto', padre_id: 'cat-alimentacion', archivada: false, duplicada: true },
  { id: 'cat-transporte', nombre: 'Transporte', tipo: 'gasto', padre_id: null, archivada: false, duplicada: false },
  { id: 'cat-gasolina', nombre: 'Gasolina', tipo: 'gasto', padre_id: 'cat-transporte', archivada: false, duplicada: false },
  { id: 'cat-salario', nombre: 'Salario', tipo: 'ingreso', padre_id: null, archivada: false, duplicada: false },
];

const CATEGORIAS_CON_HISTORIAL = new Set(['cat-alimentacion', 'cat-mercado', 'cat-delivery']);

export async function listarCategorias(incluir_archivadas = false): Promise<Categoria[]> {
  if (!usarTauri()) {
    await esperar(200);
    return categoriasMock.filter((c) => incluir_archivadas || !c.archivada);
  }
  return await invoke<Categoria[]>('listar_categorias', { incluir_archivadas });
}

export async function crearCategoria(params: CrearCategoriaRequest): Promise<Categoria> {
  if (!usarTauri()) {
    await esperar(250);
    const limpio = params.nombre.trim();
    if (!limpio) {
      throw { campo: 'nombre', mensaje: 'El nombre de la categoría no puede estar vacío.' } satisfies ErrorCampo;
    }

    const padreId = params.padre_id ?? null;
    let tipoFinal: TipoCategoria = params.tipo ?? 'gasto';

    if (padreId !== null) {
      const padre = categoriasMock.find((c) => c.id === padreId);
      if (!padre) {
        throw { campo: 'padre_id', mensaje: 'La categoría padre no existe.' } satisfies ErrorCampo;
      }
      if (padre.padre_id !== null) {
        throw { campo: 'padre_id', mensaje: 'No se permiten categorías de tercer nivel.' } satisfies ErrorCampo;
      }
      tipoFinal = padre.tipo;
    }

    const repetida = categoriasMock.some(
      (c) =>
        !c.archivada &&
        c.padre_id === padreId &&
        normalizarTexto(c.nombre) === normalizarTexto(limpio),
    );
    if (repetida) {
      throw {
        campo: 'nombre',
        mensaje: `Ya existe una categoría hermana llamada «${limpio}».`,
      } satisfies ErrorCampo;
    }

    const nueva: Categoria = {
      id: `cat-${crypto.randomUUID()}`,
      nombre: limpio,
      tipo: tipoFinal,
      padre_id: padreId,
      archivada: false,
      duplicada: false,
    };
    categoriasMock = [...categoriasMock, nueva];
    return nueva;
  }

  return await invoke<Categoria>('crear_categoria', { ...params });
}

export async function renombrarCategoria(params: RenombrarCategoriaRequest): Promise<void> {
  if (!usarTauri()) {
    await esperar(200);
    const limpio = params.nombre.trim();
    if (!limpio) {
      throw { campo: 'nombre', mensaje: 'El nombre no puede estar vacío.' } satisfies ErrorCampo;
    }
    categoriasMock = categoriasMock.map((c) =>
      c.id === params.id ? { ...c, nombre: limpio, duplicada: false } : c,
    );
    return;
  }
  return await invoke<void>('renombrar_categoria', { ...params });
}

export async function archivarCategoria(id: string): Promise<void> {
  if (!usarTauri()) {
    await esperar(200);
    categoriasMock = categoriasMock.map((c) =>
      c.id === id || c.padre_id === id ? { ...c, archivada: true, duplicada: false } : c,
    );
    return;
  }
  return await invoke<void>('archivar_categoria', { id });
}

export async function eliminarCategoria(id: string): Promise<void> {
  if (!usarTauri()) {
    await esperar(200);
    const tieneHijaConHistorial = categoriasMock.some(
      (c) => c.padre_id === id && CATEGORIAS_CON_HISTORIAL.has(c.id),
    );
    if (CATEGORIAS_CON_HISTORIAL.has(id) || tieneHijaConHistorial) {
      throw {
        campo: 'general',
        mensaje: 'Esta categoría ya tiene movimientos o presupuestos asociados y no puede eliminarse.',
        ofrecer_archivar: true,
      } satisfies ErrorCampo;
    }
    categoriasMock = categoriasMock.filter((c) => c.id !== id && c.padre_id !== id);
    return;
  }
  return await invoke<void>('eliminar_categoria', { id });
}

export async function sugerirCategoria(texto: string): Promise<SugerenciaCategoria | null> {
  const limpio = texto.trim();
  if (!limpio) return null;

  if (!usarTauri()) {
    await esperar(150);
    const norm = normalizarTexto(limpio);
    if (norm.includes('mercado') || norm.includes('super')) {
      return {
        categoria_id: 'cat-mercado',
        categoria: 'Mercado',
        motivo: "la usaste en 'Mercado del sábado'",
      };
    }
    if (norm.includes('gasolina') || norm.includes('tanque')) {
      return {
        categoria_id: 'cat-gasolina',
        categoria: 'Gasolina',
        motivo: "la usaste en 'Gasolina'",
      };
    }
    return null;
  }

  return await invoke<SugerenciaCategoria | null>('sugerir_categoria', { texto: limpio });
}
