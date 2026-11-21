import { invoke } from '@tauri-apps/api/core';

export interface EstadoSincronizacion {
  ultima_sincronizacion: string | null;
  pendientes: number;
  en_cola: number;
}

export interface PendienteAplicar {
  origen_id: string;
  grupo_id: string;
  datos: {
    grupo_nombre?: string;
    gasto_id?: string;
    concepto: string;
    fecha: string;
    moneda: string;
    monto: string | number;
    con_residuo?: boolean;
  };
  llegada?: string;
}

export interface ItemColaGasto {
  orden: number;
  clave_idempotencia: string;
  grupo_id: string;
  cuerpo: {
    concepto: string;
    monto: string | number;
    fecha: string;
    pagador?: string;
    regla?: string;
  };
  estado: 'pendiente' | 'rechazado';
  motivo_rechazo?: string | null;
  creado_en?: string;
  actualizado_en?: string;
}

export interface ResultadoSincronizar {
  aplicados: number;
  pendientes: number;
  ignorados: number;
  ultima_sincronizacion: string | null;
  enviados: number;
  rechazados: number;
}

const FORZAR_SIMULACION = false;

let cuentasGrupoMock: Record<string, string> = {};
let ultimaSincronizacionMock: string | null = '2026-11-21T12:30:00Z';

let pendientesMock: PendienteAplicar[] = [
  {
    origen_id: 'pend-1',
    grupo_id: 'grp-1', 
    datos: {
      grupo_nombre: 'Viaje a Mérida',
      gasto_id: 'gst-101',
      concepto: 'Almuerzo en el páramo',
      fecha: '2026-11-20',
      moneda: 'USD',
      monto: '33.33',
      con_residuo: true,
    },
    llegada: '2026-11-20T15:00:00Z',
  },
];

let colaGastosMock: ItemColaGasto[] = [
  {
    orden: 1,
    clave_idempotencia: 'cola-1',
    grupo_id: 'grp-1',
    cuerpo: {
      concepto: 'Cena de despedida',
      monto: '45.00',
      fecha: '2026-11-21',
    },
    estado: 'pendiente',
    motivo_rechazo: null,
  },
  {
    orden: 2,
    clave_idempotencia: 'cola-2',
    grupo_id: 'grp-1',
    cuerpo: {
      concepto: 'Taxi aeropuerto',
      monto: '20.00',
      fecha: '2026-11-21',
    },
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

  return await invoke<EstadoSincronizacion>('estado_sincronizacion');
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
      enviados: 0,
      rechazados: colaGastosMock.filter((i) => i.estado === 'rechazado').length,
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

  return await invoke<PendienteAplicar[]>('listar_pendientes');
}

export async function listarColaGastos(): Promise<ItemColaGasto[]> {
  if (!checkIsTauri()) {
    return [...colaGastosMock];
  }

  return await invoke<ItemColaGasto[]>('listar_cola');
}

export async function reiniciarCursorDemo(): Promise<void> {
  if (!checkIsTauri()) {
    ultimaSincronizacionMock = null;
    return;
  }

  await invoke('reiniciar_cursor');
}
