import { invoke } from '@tauri-apps/api/core';

// Contrato de la Entrega 10. Montos como texto; sin datos en el rango, lista
// vacía. Un mes o una categoría con `faltante` no trae total.

export interface Faltante {
  origen: string;
  destino: string;
  /** AAAA-MM-DD: hasta esa fecha no había tasa para el par. */
  hasta_fecha: string;
}

export interface RangoInforme {
  desde: string; // AAAA-MM-DD
  hasta: string; // AAAA-MM-DD
  cuenta_id?: string | null;
}

export interface ComposicionPatrimonio {
  cuenta: string;
  moneda: string;
  saldo: string;
  valor_base?: string;
}

export interface MesPatrimonio {
  mes: string; // AAAA-MM
  total?: string;
  faltante?: Faltante;
}

export interface ComposicionMoneda {
  moneda: string;
  total_original: string;
  valor_base?: string;
}

export interface InformePatrimonio {
  moneda_base: string;
  composicion: ComposicionPatrimonio[];
  composicion_moneda: ComposicionMoneda[]; 
  evolucion: MesPatrimonio[];
}

export type EstadoLimite = 'en_orden' | 'cerca' | 'excedido' | 'sin_calcular';

export interface GastoCategoriaInforme {
  categoria_id: string;
  categoria: string;
  total?: string;
  limite?: string;
  estado?: EstadoLimite;
  subcategorias: GastoCategoriaInforme[];
  faltante?: Faltante;
}

export interface MesEvolucion {
  mes: string; // AAAA-MM
  ingresos?: string;
  gastos?: string;
  neto?: string;
  faltante?: Faltante;
}

export interface VersionApp {
  version: string;
  plataforma: string;
  /** URL del servidor de esta compilación (no está en el contrato). */
  servidor: string;
}

/** Errores de los comandos: `campo` es "desde", "cuenta_id" o "general". */
export interface ErrorInforme {
  campo: string;
  mensaje: string;
}

export async function informePatrimonio(rango: RangoInforme): Promise<InformePatrimonio> {
  return await invoke<InformePatrimonio>('informe_patrimonio', {
    desde: rango.desde,
    hasta: rango.hasta,
    cuenta_id: rango.cuenta_id || null,
  });
}

export async function informeGastoCategoria(
  rango: RangoInforme & { categoria_id?: string | null },
): Promise<GastoCategoriaInforme[]> {
  return await invoke<GastoCategoriaInforme[]>('informe_gasto_categoria', {
    desde: rango.desde,
    hasta: rango.hasta,
    cuenta_id: rango.cuenta_id || null,
    categoria_id: rango.categoria_id || null,
  });
}

export async function informeEvolucionMensual(rango: RangoInforme): Promise<MesEvolucion[]> {
  return await invoke<MesEvolucion[]>('informe_evolucion_mensual', {
    desde: rango.desde,
    hasta: rango.hasta,
    cuenta_id: rango.cuenta_id || null,
  });
}

export async function versionApp(): Promise<VersionApp> {
  return await invoke<VersionApp>('version_app');
}
