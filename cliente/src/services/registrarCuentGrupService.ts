import { invoke } from '@tauri-apps/api/core';

export interface EstadoSincronizacion {
  ultima_sincronizacion: string | null;
  pendientes: number;
  en_cola: number;
  sesion_vencida?: boolean;
  sin_conexion?: boolean;
}

export interface ResultadoSincronizar {
  aplicados?: number;
  pendientes?: number;
  ignorados?: number;
  ultima_sincronizacion?: string | null;
  sesion_vencida?: boolean;
  sin_conexion?: boolean;
}

export interface PendienteAplicar {
  id: string;
  grupo_id: string;
  grupo_nombre?: string;
  gasto_id?: string;
  concepto: string;
  fecha: string;
  moneda: string;
  monto: string;
  con_residuo?: boolean;
}

export interface ItemColaGasto {
  id: string;
  grupo_id: string;
  concepto: string;
  monto: string;
  moneda: string;
  estado: 'pendiente' | 'enviado' | 'rechazado';
  motivo_rechazo?: string | null;
}

// Bandera para forzar simulación web si se desea probar sin backend
const FORZAR_SIMULACION = false;

// Estado local de respaldo en memoria cuando se prueba fuera de Tauri
// o mientras algún comando aún no está registrado en el backend
let cuentasGrupoMock: Record<string, string> = {};
//let ultimaSincronizacionMock: string | null = null;
let ultimaSincronizacionMock: string | null = '2026-11-21T12:30:00Z';

let pendientesMock: PendienteAplicar[] = [
  {
    id: 'pend-1',
    grupo_id: 'grp-1', 
    grupo_nombre: 'Viaje a Mérida',
    gasto_id: 'gst-101',
    concepto: 'Viaje a Mérida · Almuerzo en el páramo',
    fecha: '2026-11-20',
    moneda: 'USD',
    monto: '33.33',
    con_residuo: true,
  },
];

let colaGastosMock: ItemColaGasto[] = [
  {
    id: 'cola-1',
    grupo_id: 'grp-1',
    concepto: 'Cena de despedida',
    monto: '45.00',
    moneda: 'USD',
    estado: 'pendiente',
    motivo_rechazo: null,
  },
  {
    id: 'cola-2',
    grupo_id: 'grp-1',
    concepto: 'Taxi aeropuerto',
    monto: '20.00',
    moneda: 'USD',
    estado: 'rechazado',
    motivo_rechazo: 'El grupo fue cerrado por el administrador.',
  },
];

const checkIsTauri = () =>
  !FORZAR_SIMULACION &&
  typeof window !== 'undefined' &&
  Boolean((window as any).__TAURI_INTERNALS__);


export async function obtenerCuentaGrupo(grupoId: string): Promise<string> {
  if (!checkIsTauri()) {
    return cuentasGrupoMock[grupoId] ?? '';
  }

  try {
    const res = await invoke<string | { cuenta_id?: string | null } | null>('obtener_cuenta_grupo', {
      grupo_id: grupoId,
    });
    if (typeof res === 'string') return res;
    return res?.cuenta_id ?? cuentasGrupoMock[grupoId] ?? '';
  } catch {
    return cuentasGrupoMock[grupoId] ?? '';
  }
}

export async function elegirCuentaDeGrupo(grupoId: string, cuentaId: string): Promise<void> {
  cuentasGrupoMock[grupoId] = cuentaId;

  if (!checkIsTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 200));
    // Simula aplicar automáticamente los pendientes de ese grupo al elegir cuenta
    if (cuentaId) {
      pendientesMock = pendientesMock.filter((p) => p.grupo_id !== grupoId);
    }
    return;
  }

  await invoke('elegir_cuenta_grupo', {
    grupo_id: grupoId,
    cuenta_id: cuentaId,
  });
}

export async function obtenerEstadoSincronizacion(): Promise<EstadoSincronizacion> {
  if (!checkIsTauri()) {
    return {
      ultima_sincronizacion: ultimaSincronizacionMock,
      pendientes: pendientesMock.length,
      en_cola: colaGastosMock.filter((i) => i.estado === 'pendiente').length,
    };
  }

  try {
    const res = await invoke<EstadoSincronizacion>('estado_sincronizacion');
    return {
      ultima_sincronizacion: res?.ultima_sincronizacion ?? ultimaSincronizacionMock,
      pendientes: Number(res?.pendientes ?? 0),
      en_cola: Number(res?.en_cola ?? 0),
      sesion_vencida: Boolean(res?.sesion_vencida),
      sin_conexion: Boolean(res?.sin_conexion),
    };
  } catch {
    return {
      ultima_sincronizacion: ultimaSincronizacionMock,
      pendientes: 0,
      en_cola: 0,
    };
  }
}

export async function ejecutarSincronizar(): Promise<ResultadoSincronizar> {
  if (!checkIsTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    const ahora = new Date().toISOString();
    ultimaSincronizacionMock = ahora;
    return {
      aplicados: 0,
      pendientes: pendientesMock.length,
      ignorados: 0,
      ultima_sincronizacion: ahora,
    };
  }

  const res = await invoke<ResultadoSincronizar>('sincronizar');
  if (res?.ultima_sincronizacion) {
    ultimaSincronizacionMock = res.ultima_sincronizacion;
  }
  return res;
}

export async function listarPendientesAplicar(): Promise<PendienteAplicar[]> {
  if (!checkIsTauri()) {
    return [...pendientesMock];
  }

  try {
    const res = await invoke<any>('listar_pendientes');
    const lista = Array.isArray(res) ? res : (res?.pendientes ?? []);
    return lista.map((p: any, idx: number) => ({
      id: String(p.id ?? p.evento_id ?? `pend-${idx}`),
      grupo_id: String(p.grupo_id ?? ''),
      grupo_nombre: p.grupo_nombre,
      gasto_id: p.gasto_id,
      concepto: String(p.concepto ?? 'Gasto de grupo'),
      fecha: String(p.fecha ?? ''),
      moneda: String(p.moneda ?? '').toUpperCase(),
      monto: String(p.monto ?? '0.00'),
      con_residuo: Boolean(p.con_residuo),
    }));
  } catch {
    return [];
  }
}

export async function listarColaGastos(): Promise<ItemColaGasto[]> {
  if (!checkIsTauri()) {
    return [...colaGastosMock];
  }

  try {
    const res = await invoke<any>('listar_cola');
    const lista = Array.isArray(res) ? res : (res?.cola ?? res?.items ?? []);
    return lista.map((item: any, idx: number) => ({
      id: String(item.id ?? item.clave_idempotencia ?? `cola-${idx}`),
      grupo_id: String(item.grupo_id ?? item.datos?.grupo_id ?? ''),
      concepto: String(item.concepto ?? item.datos?.concepto ?? 'Gasto en cola'),
      monto: String(item.monto ?? item.datos?.monto ?? '0.00'),
      moneda: String(item.moneda ?? item.datos?.moneda ?? '').toUpperCase(),
      estado:
        item.estado === 'enviado' || item.estado === 'rechazado'
          ? item.estado
          : 'pendiente',
      motivo_rechazo: item.motivo_rechazo ?? null,
    }));
  } catch {
    return [];
  }
}

export async function reiniciarCursorDemo(): Promise<void> {
  if (!checkIsTauri()) {
    ultimaSincronizacionMock = null;
    return;
  }

  await invoke('reiniciar_cursor');
}
