import { invoke } from '@tauri-apps/api/core';

// --- Contrato de los gastos de grupo (Entrega 6, commands/social.rs) ---
// La vista previa es local (el mismo crate de división que usa el servidor);
// registrar el gasto va al servidor, que recalcula y es el que vale.
// Errores: `{ campo?, mensaje }`, `{ sin_conexion: true }` o `{ sin_sesion: true }`.

export type TipoRegla = 'iguales' | 'porcentajes' | 'montos';

export interface ParticipanteRegla {
  usuario: string;
  /** Porcentaje ("50") o monto ("33.50") en texto; no se envía en partes iguales. */
  valor?: string;
}

export interface ReglaDivision {
  tipo: TipoRegla;
  participantes: ParticipanteRegla[];
}

export interface Parte {
  usuario: string;
  monto: string;
  /** true si esta parte recibió 0,01 del residuo. */
  con_residuo: boolean;
}

export interface GastoGrupoRequest {
  grupo_id: string;
  concepto: string;
  monto: string;
  fecha: string;
  pagador: string;
  regla: ReglaDivision;
}

export interface ErrorSocial {
  campo: string;
  mensaje: string;
}

/** Normaliza lo que llega al `catch` de `invoke` a `{ campo, mensaje }`. */
export function aErrorSocial(err: unknown): ErrorSocial {
  if (err && typeof err === 'object') {
    if ('sin_conexion' in err) {
      return { campo: 'general', mensaje: 'No hay conexión con el servidor. Inténtalo cuando vuelvas a estar en línea.' };
    }
    if ('sin_sesion' in err) {
      return { campo: 'general', mensaje: 'Tu sesión no está activa. Inicia sesión para usar los grupos.' };
    }
    if ('mensaje' in err) {
      const { campo, mensaje } = err as { campo?: string; mensaje: string };
      return { campo: campo ?? 'general', mensaje };
    }
  }
  return { campo: 'general', mensaje: 'Ocurrió un error inesperado. Intenta de nuevo.' };
}

export async function previsualizarDivision(monto: string, regla: ReglaDivision): Promise<Parte[]> {
  return await invoke<Parte[]>('previsualizar_division', { monto, regla: { ...regla } });
}

/** Devuelve el gasto tal como lo guardó el servidor (con sus partes). */
export async function registrarGastoGrupo(data: GastoGrupoRequest): Promise<unknown> {
  return await invoke('registrar_gasto_grupo', { ...data, regla: { ...data.regla } });
}
