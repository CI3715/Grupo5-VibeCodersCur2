import { invoke } from '@tauri-apps/api/core';
import { formatearMonto } from '../utils/montos';

// --- Contrato con los comandos Tauri de la Entrega 4 (commands/cambio.rs) ---
// Los valores viajan como texto ("887.00") y nunca se pasan a número.
// Los errores llegan como `{ campo, mensaje }`: "origen", "destino", "valor",
// "fecha", "fuente", "codigo", "nombre", "simbolo", "decimales" o "general".

export interface MonedaCatalogo {
  codigo: string;
  nombre: string;
  simbolo: string;
  decimales: number;
  /** VES, USD, EUR y USDT: no se pueden modificar ni eliminar. */
  de_fabrica: boolean;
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
  /** Cuántas unidades de `destino` vale 1 unidad de `origen`. */
  valor: string;
  fecha: string;
  fuente: string;
}

export interface TasaHistorial {
  id: string;
  valor: string;
  fecha: string;
  fuente: string;
}

/** Historial de un par ("USD→VES") en el orden en que se registraron. */
export interface HistorialPar {
  par: string;
  historial: TasaHistorial[];
}

export interface TasaRegistrada extends TasaHistorial {
  par: string;
  origen: string;
  destino: string;
}

export async function listarMonedas(): Promise<MonedaCatalogo[]> {
  return await invoke<MonedaCatalogo[]>('listar_monedas');
}

export async function crearMoneda(data: CrearMonedaRequest): Promise<MonedaCatalogo> {
  return await invoke<MonedaCatalogo>('crear_moneda', { ...data });
}

export async function registrarTasa(data: RegistrarTasaRequest): Promise<TasaRegistrada> {
  return await invoke<TasaRegistrada>('registrar_tasa', { ...data });
}

export async function eliminarTasa(tasa_id: string): Promise<void> {
  await invoke('eliminar_tasa', { tasa_id });
}

export async function listarTasas(): Promise<HistorialPar[]> {
  return await invoke<HistorialPar[]>('listar_tasas');
}

export async function obtenerMonedaBase(): Promise<string> {
  return await invoke<string>('obtener_moneda_base');
}

export async function cambiarMonedaBase(codigo: string): Promise<string> {
  return await invoke<string>('cambiar_moneda_base', { codigo });
}

/** "USD→VES" a ["USD", "VES"]. */
export function separarPar(par: string): [string, string] {
  const [origen, destino] = par.split('→');
  return [origen, destino];
}

/** Formato local respetando los decimales con que se registró ("887.5" es "887,5"). */
export function formatearValor(valor: string): string {
  const decimales = valor.split('.')[1]?.length ?? 0;
  return formatearMonto(valor, decimales);
}

/** "2026-10-20" a "20/10/2026". */
export function formatearFecha(fecha: string): string {
  const [anio, mes, dia] = fecha.split('-');
  return dia && mes && anio ? `${dia}/${mes}/${anio}` : fecha;
}
