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
  /** "Alimentación > Mercado", o solo el nombre si es de primer nivel. */
  ruta: string;
  motivo: string;
}

/** Alias que usan los formularios. */
export type ErrorComando = ErrorCampo;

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

/** Para un <select>: cada principal seguida de sus subcategorías, como "Alimentación › Mercado". */
export function opcionesCategoria(categorias: Categoria[]): { id: string; etiqueta: string }[] {
  const nombre = new Map(categorias.map((c) => [c.id, c.nombre]));
  const hijas = (id: string) => categorias.filter((c) => c.padre_id === id);
  const principales = categorias.filter((c) => !c.padre_id || !nombre.has(c.padre_id));
  return principales.flatMap((p) => [
    { id: p.id, etiqueta: p.nombre },
    ...hijas(p.id).map((h) => ({ id: h.id, etiqueta: `${p.nombre} › ${h.nombre}` })),
  ]);
}

export async function listarCategorias(incluir_archivadas = false): Promise<Categoria[]> {
  return await invoke<Categoria[]>('listar_categorias', { incluir_archivadas });
}

export async function crearCategoria(params: CrearCategoriaRequest): Promise<Categoria> {
  return await invoke<Categoria>('crear_categoria', { ...params });
}

export async function renombrarCategoria(params: RenombrarCategoriaRequest): Promise<void> {
  return await invoke<void>('renombrar_categoria', { ...params });
}

export async function archivarCategoria(id: string): Promise<void> {
  return await invoke<void>('archivar_categoria', { id });
}

export async function eliminarCategoria(id: string): Promise<void> {
  return await invoke<void>('eliminar_categoria', { id });
}

export async function sugerirCategoria(texto: string): Promise<SugerenciaCategoria | null> {
  const limpio = texto.trim();
  if (!limpio) return null;

  return await invoke<SugerenciaCategoria | null>('sugerir_categoria', { texto: limpio });
}
