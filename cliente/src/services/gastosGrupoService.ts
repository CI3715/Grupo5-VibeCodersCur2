import { invoke } from '@tauri-apps/api/core';
import { aUnidades, deUnidades } from '../utils/montos';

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

// Fuera de Tauri (`npm run dev` en el navegador) se usan datos de mentira.
function usarTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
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
  if (!usarTauri()) return simularDivision(monto, regla);
  return await invoke<Parte[]>('previsualizar_division', { monto, regla: { ...regla } });
}

/** Devuelve el gasto tal como lo guardó el servidor (con sus partes). */
export async function registrarGastoGrupo(data: GastoGrupoRequest): Promise<unknown> {
  if (!usarTauri()) {
    const partes = simularDivision(data.monto, data.regla);
    return { id: `sim-${Date.now()}`, ...data, partes };
  }
  return await invoke('registrar_gasto_grupo', { ...data, regla: { ...data.regla } });
}

// --- Simulación para el navegador ---
// Réplica simple del crate `division` solo para ver la pantalla sin Tauri: en
// la app de escritorio siempre se usa el crate real.
function simularDivision(monto: string, regla: ReglaDivision): Parte[] {
  const total = aUnidades(monto, 2);
  if (total === null || total <= BigInt(0)) {
    throw { campo: 'monto', mensaje: 'El monto debe ser mayor que 0 y tener como máximo dos decimales.' };
  }
  const participantes = [...regla.participantes].sort((a, b) => a.usuario.localeCompare(b.usuario));
  if (participantes.length === 0) {
    throw { campo: 'regla', mensaje: 'La división necesita al menos un participante.' };
  }

  const valores = participantes.map((p) => aUnidades(p.valor ?? '', 2) ?? BigInt(0));
  const suma = valores.reduce((a, b) => a + b, BigInt(0));
  let truncadas: bigint[];
  if (regla.tipo === 'iguales') {
    truncadas = participantes.map(() => total / BigInt(participantes.length));
  } else if (regla.tipo === 'porcentajes') {
    if (suma !== BigInt(10000)) {
      const dif = suma < BigInt(10000) ? ['faltan', BigInt(10000) - suma] : ['sobran', suma - BigInt(10000)];
      throw { campo: 'regla', mensaje: `Los porcentajes suman ${textoPorcentaje(suma)}; ${dif[0]} ${textoPorcentaje(dif[1] as bigint)}` };
    }
    truncadas = valores.map((v) => (total * v) / BigInt(10000));
  } else {
    if (suma !== total) {
      const dif = suma < total ? ['faltan', total - suma] : ['sobran', suma - total];
      throw { campo: 'regla', mensaje: `Los montos suman ${deUnidades(suma, 2).replace('.', ',')}; ${dif[0]} ${deUnidades(dif[1] as bigint, 2).replace('.', ',')}` };
    }
    truncadas = valores;
  }

  const residuo = Number(total - truncadas.reduce((a, b) => a + b, BigInt(0)));
  return participantes.map((p, i) => ({
    usuario: p.usuario,
    monto: deUnidades(truncadas[i] + BigInt(i < residuo ? 1 : 0), 2),
    con_residuo: i < residuo,
  }));
}

function textoPorcentaje(centesimas: bigint): string {
  const texto = deUnidades(centesimas, 2).replace(/\.?0+$/, '');
  return texto.replace('.', ',');
}
