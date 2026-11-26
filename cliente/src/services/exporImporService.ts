import { invoke } from '@tauri-apps/api/core';

export type TipoErrorLibro =
  | 'frase_incorrecta'
  | 'version_no_soportada'
  | 'archivo_invalido'
  | 'destino_inaccesible'
  | 'credenciales_rechazadas';

export interface ErrorContratoLibro {
  tipo: TipoErrorLibro;
  mensaje: string;
  detalle?: string;
}

export interface EventoRechazado {
  id: string;
  motivo: string;
}

export interface ExportarLibroRequest {
  ruta: string;
  cifrar: boolean;
  frase?: string;
}

export interface ExportarLibroResponse {
  eventos: number;
}

export interface ImportarLibroRequest {
  ruta: string;
  frase?: string;
}

export interface ImportarLibroResponse {
  nuevos: number;
  existentes: number;
  rechazados: EventoRechazado[];
}

export type TipoDestinoSincronizacion = 'git' | 'carpeta';

export interface ConfigurarSincronizacionRequest {
  tipo: TipoDestinoSincronizacion;
  destino: string;
  credenciales?: string;
  frase: string;
}

export interface SincronizarLibroResponse {
  enviados: number;
  recibidos: number;
  rechazados: EventoRechazado[];
  ultima_sincronizacion: string | null;
}

export interface EstadoSincronizacionLibroResponse {
  configurada: boolean;
  tipo: TipoDestinoSincronizacion | null;
  destino: string | null;
  ultima_sincronizacion: string | null;
}

const FORZAR_SIMULACION = false;

function esEntornoTauri(): boolean {
  return (
    !FORZAR_SIMULACION &&
    typeof window !== 'undefined' &&
    Boolean((window as any).__TAURI_INTERNALS__)
  );
}

/**
 * Traduce los errores del contrato a mensajes claros para el usuario,
 * evitando mostrar trazas técnicas o detalles internos del sistema.
 */
export function formatearErrorLibro(err: any): string {
  let payload = err;

  if (typeof err === 'string') {
    const trimmed = err.trim();
    if (trimmed.startsWith('{')) {
      try {
        payload = JSON.parse(trimmed);
      } catch {
        // Si no es JSON válido, sigue como string normal
      }
    }
  }

  const tipo: TipoErrorLibro | undefined = payload?.tipo;

  switch (tipo) {
    case 'frase_incorrecta':
      return 'La frase de seguridad es incorrecta. Verifica e inténtalo de nuevo.';
    case 'version_no_soportada':
      return 'La versión de este archivo de respaldo no es compatible con la aplicación.';
    case 'archivo_invalido':
      return 'El archivo seleccionado no es válido o está dañado.';
    case 'destino_inaccesible':
      return 'No se puede acceder al destino configurado. Revisa la ruta o el acceso.';
    case 'credenciales_rechazadas':
      return 'Las credenciales fueron rechazadas. Revisa los datos de acceso.';
    default: {
      if (typeof payload === 'string' && !payload.includes('\n') && !payload.includes('at ')) {
        return payload;
      }
      if (payload?.mensaje && typeof payload.mensaje === 'string') {
        return payload.mensaje;
      }
      return 'Ocurrió un error al procesar la solicitud.';
    }
  }
}

export async function exportarLibro(
  data: ExportarLibroRequest
): Promise<ExportarLibroResponse> {
  if (!esEntornoTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 350));
    if (!data.ruta.trim()) {
      throw {
        tipo: 'archivo_invalido',
        mensaje: 'Debes indicar una ruta de destino para exportar.',
      } satisfies ErrorContratoLibro;
    }
    if (data.cifrar && (!data.frase || data.frase.length < 12)) {
      throw {
        tipo: 'frase_incorrecta',
        mensaje: 'La frase debe tener al menos 12 caracteres.',
      } satisfies ErrorContratoLibro;
    }
    return { eventos: 44 };
  }

  return await invoke<ExportarLibroResponse>('exportar_libro', {
    ruta: data.ruta,
    cifrar: data.cifrar,
    frase: data.cifrar ? data.frase : undefined,
  });
}

export async function importarLibro(
  data: ImportarLibroRequest
): Promise<ImportarLibroResponse> {
  if (!esEntornoTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    if (!data.ruta.trim()) {
      throw {
        tipo: 'archivo_invalido',
        mensaje: 'Debes seleccionar un archivo válido para importar.',
      } satisfies ErrorContratoLibro;
    }
    return {
      nuevos: 4,
      existentes: 40,
      rechazados: [],
    };
  }

  return await invoke<ImportarLibroResponse>('importar_libro', {
    ruta: data.ruta,
    frase: data.frase || undefined,
  });
}

export async function configurarSincronizacionLibro(
  data: ConfigurarSincronizacionRequest
): Promise<void> {
  if (!esEntornoTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 350));
    if (!data.destino.trim()) {
      throw {
        tipo: 'destino_inaccesible',
        mensaje: 'Debes indicar una ruta o URL de destino.',
      } satisfies ErrorContratoLibro;
    }
    return;
  }

  await invoke('configurar_sincronizacion', {
    tipo: data.tipo,
    destino: data.destino,
    credenciales: data.credenciales || undefined,
    frase: data.frase,
  });
}

export async function sincronizarLibro(): Promise<SincronizarLibroResponse> {
  if (!esEntornoTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 450));
    return {
      enviados: 2,
      recibidos: 4,
      rechazados: [],
      ultima_sincronizacion: new Date().toLocaleString('es-VE'),
    };
  }

  return await invoke<SincronizarLibroResponse>('sincronizar_libro');
}

export async function estadoSincronizacionLibro(): Promise<EstadoSincronizacionLibroResponse> {
  if (!esEntornoTauri()) {
    await new Promise((resolve) => setTimeout(resolve, 250));
    return {
      configurada: false,
      tipo: null,
      destino: null,
      ultima_sincronizacion: null,
    };
  }

  return await invoke<EstadoSincronizacionLibroResponse>('estado_sincronizacion_libro');
}
