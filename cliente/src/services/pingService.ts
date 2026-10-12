import { invoke } from '@tauri-apps/api/core';

export interface Moneda {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: number;
}

export interface Cuenta {
  id?: number;
  nombre: string;
  tipo: 'efectivo' | 'banco' | 'billetera digital';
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
  tipo: 'efectivo' | 'banco' | 'billetera digital';
  moneda: string;
  saldo_inicial: string;
}

// Bandera para forzar simulación web si se desea probar sin backend
const FORZAR_SIMULACION = true;

export async function obtenerMonedas(): Promise<Moneda[]> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return [
      { codigo: 'VES', nombre: 'Bolívar', simbolo: 'Bs.', decimales: 2 },
      { codigo: 'USD', nombre: 'Dólar estadounidense', simbolo: '$', decimales: 2 },
      { codigo: 'EUR', nombre: 'Euro', simbolo: '€', decimales: 2 },
      { codigo: 'USDT', nombre: 'Tether (dólar digital)', simbolo: 'USDT', decimales: 2 },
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
        { id: 1, nombre: 'Cartera', tipo: 'efectivo', moneda: 'VES', saldo: '1.250,50' },
        { id: 2, nombre: 'Cuenta nómina', tipo: 'banco', moneda: 'USD', saldo: '300,00' },
      ],
      subtotales: [
        { moneda: 'VES', total: '1.250,50' },
        { moneda: 'USD', total: '300,00' },
      ],
    };
  }

  return await invoke<ListarCuentasResponse>('listar_cuentas');
}

export async function crearCuenta(data: CrearCuentaRequest): Promise<any> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 400));
    // Simulación de validación de error si el nombre está vacio o duplicado para pruebas locales
    if (!data.nombre.trim()) {
      throw { campo: 'nombre', mensaje: 'El nombre de la cuenta es obligatorio.' };
    }
    return { ok: true };
  }

  return await invoke('crear_cuenta', data);
}
