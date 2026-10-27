import { invoke } from '@tauri-apps/api/core';

export interface Moneda {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: number;
  de_fabrica?: boolean; // Añadido para diferenciar de fábrica vs propias 
}

export interface Cuenta {
  id?: string;
  nombre: string;
  tipo: 'efectivo' | 'banco' | 'billetera' | 'tarjeta';
  moneda: string;
  saldo: string; 
}

export interface Subtotal {
  moneda: string;
  total: string;
}

export interface ListarCuentasResponse {
  cuentas: Cuenta[];
  subtotales: Subtotal[];
}

export interface CrearCuentaRequest {
  nombre: string;
  tipo: 'efectivo' | 'banco' | 'billetera' | 'tarjeta';
  moneda: string;
  saldo_inicial: string;
}

// --- NUEVAS INTERFACES DE LA ENTREGA 4 ---

export interface TasaUsada {
  origen: string;
  destino: string;
  valor: string;
  fecha: string;
  fuente: string;
  inversa: boolean;
}

export interface FaltanteTasa {
  origen: string;
  destino: string;
  hasta_fecha: string;
}

export interface RespuestaPatrimonio {
  moneda_base: string;
  cuentas: Array<{ nombre: string; moneda: string; saldo: string | number }>;
  subtotales: Array<{ moneda: string; total: string | number }>;
  consolidado: {
    total: string | number;
    tasas_usadas: TasaUsada[];
  } | null;
  faltantes: FaltanteTasa[];
}

export interface CrearMonedaRequest {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: number;
}

export interface RegistrarTasaRequest {
  origen: string;
  destino: string;
  valor: string;
  fecha: string;
  fuente: string;
}

export interface HistorialTasaItem {
  id: string;
  valor: string;
  fecha: string;
  fuente: string;
}

export interface TasaParAgrupado {
  par: string; // ej: "USD→VES"
  historial: HistorialTasaItem[];
}

// Bandera para forzar simulación web si se desea probar sin backend
const FORZAR_SIMULACION = true;

export async function obtenerMonedas(): Promise<Moneda[]> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return [
      { codigo: 'VES', nombre: 'Bolívar', simbolo: 'Bs.', decimales: 2, de_fabrica: true },
      { codigo: 'USD', nombre: 'Dólar estadounidense', simbolo: '$', decimales: 2, de_fabrica: true },
      { codigo: 'EUR', nombre: 'Euro', simbolo: '€', decimales: 2, de_fabrica: true },
      { codigo: 'USDT', nombre: 'Tether (dólar digital)', simbolo: 'USDT', decimales: 2, de_fabrica: true },
    ];
  }

  return await invoke<Moneda[]>('listar_monedas');
}

export async function obtenerCuentas(): Promise<ListarCuentasResponse> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    return {
      cuentas: [
        { id: 'cta-1', nombre: 'Billetera dólares', tipo: 'billetera', moneda: 'USD', saldo: '1750.00' },
        { id: 'cta-2', nombre: 'Cuenta Banco Principal', tipo: 'banco', moneda: 'VES', saldo: '25000.50' },
        { id: 'cta-3', nombre: 'Efectivo en Caja', tipo: 'efectivo', moneda: 'USD', saldo: '120.00' },
      ],
      subtotales: [
        { moneda: 'USD', total: '1870.00' },
        { moneda: 'VES', total: '25000.50' },
      ],
    };
  }

  return await invoke<ListarCuentasResponse>('listar_cuentas');
}

export async function crearCuenta(data: CrearCuentaRequest): Promise<any> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    if (!data.nombre.trim()) {
      throw { campo: 'nombre', mensaje: 'El nombre de la cuenta es obligatorio.' };
    }
    return { ok: true };
  }

  return await invoke('crear_cuenta', { ...data });
}

// --- FUNCIONES NUEVAS DE LA ENTREGA 4 ---

export async function crearMoneda(data: CrearMonedaRequest): Promise<any> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  if (!isTauri) return { ok: true };
  return await invoke('crear_moneda', { ...data });
}

export async function registrarTasa(data: RegistrarTasaRequest): Promise<any> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  if (!isTauri) return { ok: true };
  return await invoke('registrar_tasa', { ...data });
}

export async function eliminarTasa(tasa_id: string): Promise<any> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  if (!isTauri) return { ok: true };
  return await invoke('eliminar_tasa', { tasaId: tasa_id });
}

export async function listarTasas(): Promise<TasaParAgrupado[]> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  if (!isTauri) return [];
  return await invoke<TasaParAgrupado[]>('listar_tasas');
}

export async function obtenerMonedaBase(): Promise<string> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  if (!isTauri) return 'USD';
  return await invoke<string>('obtener_moneda_base');
}

export async function cambiarMonedaBase(codigo: string): Promise<void> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  if (!isTauri) return;
  return await invoke('cambiar_moneda_base', { codigo });
}

export async function consultarPatrimonio(fecha: string): Promise<RespuestaPatrimonio> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  
  if (!isTauri) {
    // Simulación web reflejando todas las cuentas de la página principal
    return {
      moneda_base: 'USD',
      cuentas: [
        { nombre: 'Billetera dólares', moneda: 'USD', saldo: '1750.00' },
        { nombre: 'Cuenta Banco Principal', moneda: 'VES', saldo: '25000.50' },
        { nombre: 'Efectivo en Caja', moneda: 'USD', saldo: '120.00' }
      ],
      subtotales: [
        { moneda: 'USD', total: '1870.00' },
        { moneda: 'VES', total: '25000.50' }
      ],
      consolidado: {
        total: '1900.18',
        tasas_usadas: [
          { origen: 'VES', destino: 'USD', valor: '887.00', fecha: '2026-10-20', fuente: 'BCV', inversa: true }
        ]
      },
      faltantes: []
    };
  }

  return await invoke<RespuestaPatrimonio>('consultar_patrimonio', { fecha });
}
