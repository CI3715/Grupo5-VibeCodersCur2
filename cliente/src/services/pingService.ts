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

export async function obtenerMonedas(): Promise<any[]> {
  return await invoke<any[]>('listar_monedas');
}

export async function obtenerCuentas(): Promise<ListarCuentasResponse> {
  return await invoke<ListarCuentasResponse>('listar_cuentas');
}

export async function crearCuenta(data: CrearCuentaRequest): Promise<any> {
  return await invoke('crear_cuenta', { ...data });
}

export async function consultarPatrimonio(fecha: string): Promise<RespuestaPatrimonio> {
  return await invoke<RespuestaPatrimonio>('consultar_patrimonio', { fecha });
}
