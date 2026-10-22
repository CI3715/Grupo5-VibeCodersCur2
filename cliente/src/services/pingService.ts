import { invoke } from '@tauri-apps/api/core';

export interface Moneda {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: number;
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

// --- Interfaces de la Entrega 3: Detalle de Cuenta (Agregadas por Renata) ---

export interface Movimiento {
  id: string;
  fecha: string;
  tipo: 'ingreso' | 'gasto';
  categoria: string;
  nota?: string;
  monto_con_signo: string;
  corregido: boolean;
  ajuste_de: string | null;
}

export interface ComposicionSaldo {
  saldo_inicial: string;
  ingresos: string;
  gastos: string;
  ajustes: string;
}

export interface DetalleCuentaResponse {
  saldo_actual: string;
  composicion: ComposicionSaldo;
  movimientos: Movimiento[];
}

// Bandera para forzar simulación web si se desea probar sin backend
const FORZAR_SIMULACION = false;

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
    // Devuelve cuentas de prueba con saldos y subtotales por moneda para pruebas sin backend
    return {
      cuentas: [
        {
          id: 'cta-1',
          nombre: 'Billetera dólares',
          tipo: 'billetera',
          moneda: 'USD',
          saldo: '1750.00',
        },
        {
          id: 'cta-2',
          nombre: 'Cuenta Banco Principal',
          tipo: 'banco',
          moneda: 'VES',
          saldo: '25000.50',
        },
        {
          id: 'cta-3',
          nombre: 'Efectivo en Caja',
          tipo: 'efectivo',
          moneda: 'USD',
          saldo: '120.00',
        },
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

  // Se pasa { ...data } para corregir la firma de tipos en Tauri/Next build
  return await invoke('crear_cuenta', { ...data });
}

export async function obtenerDetalleCuenta(cuentaId: string): Promise<DetalleCuentaResponse> {
  const isTauri = !FORZAR_SIMULACION && typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__;

  if (!isTauri) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    
    // Datos de prueba basados en el ejemplo del detalle de cuenta
    return {
      saldo_actual: '1750.00',
      composicion: {
        saldo_inicial: '1000.00',
        ingresos: '800.00',
        gastos: '500.00',
        ajustes: '450.00',
      },
      movimientos: [
        {
          id: 'mov-3',
          fecha: '2026-10-20',
          tipo: 'ingreso',
          categoria: 'Ajuste de saldo',
          nota: 'Ajuste del paso 3 (monto correcto: 50,00)',
          monto_con_signo: '+450.00',
          corregido: false,
          ajuste_de: 'mov-2',
        },
        {
          id: 'mov-2',
          fecha: '2026-10-20',
          tipo: 'gasto',
          categoria: 'Alimentación',
          nota: 'Mercado del sábado (se anotó 500)',
          monto_con_signo: '-500.00',
          corregido: true,
          ajuste_de: null,
        },
        {
          id: 'mov-1',
          fecha: '2026-10-19',
          tipo: 'ingreso',
          categoria: 'Salario',
          nota: 'Cobro de nómina',
          monto_con_signo: '+800.00',
          corregido: false,
          ajuste_de: null,
        },
      ],
    };
  }

  return await invoke<DetalleCuentaResponse>('detalle_cuenta', { cuenta_id: cuentaId });
}
