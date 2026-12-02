import { invoke } from '@tauri-apps/api/core';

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

// --- INTERFACES DE LA ENTREGA 4 ---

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
  };
  faltantes: FaltanteTasa[];
}

// Bandera para forzar simulación web si se desea probar sin backend
const FORZAR_SIMULACION = false;

export async function obtenerMonedas(): Promise<any[]> {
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

  return await invoke<any[]>('listar_monedas');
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

// --- FUNCIONES DE LA ENTREGA 4 ---

export async function consultarPatrimonio(fecha: string): Promise<RespuestaPatrimonio> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;
  
  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    
    // --- ESCENARIO DE PRUEBA: Cambia a true para probar tasas faltantes en navegador ---
    const simularFaltantes = false; 

    if (simularFaltantes) {
      return {
        moneda_base: 'USD',
        cuentas: [
          { nombre: 'Billetera dólares', moneda: 'USD', saldo: '100.00' },
          { nombre: 'Cuenta Bs', moneda: 'VES', saldo: '50000.00' }
        ],
        subtotales: [
          { moneda: 'USD', total: '100.00' },
          { moneda: 'VES', total: '50000.00' }
        ],
        consolidado: {
          total: '100.00', // Parcial: solo lo que sí pudo convertirse
          tasas_usadas: []
        },
        faltantes: [
          { origen: 'VES', destino: 'USD', hasta_fecha: fecha }
        ]
      };
    }

    // Escenario por defecto completo exitoso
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
