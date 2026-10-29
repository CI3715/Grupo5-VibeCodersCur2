import { invoke } from '@tauri-apps/api/core';
import { fechaDeHoy, formatearMonto } from '../utils/montos';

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

// Fuera de Tauri (`npm run dev` en el navegador) se usan datos de mentira.
function usarTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function listarMonedas(): Promise<MonedaCatalogo[]> {
  if (!usarTauri()) return [...simulacion.monedas];
  return await invoke<MonedaCatalogo[]>('listar_monedas');
}

export async function crearMoneda(data: CrearMonedaRequest): Promise<MonedaCatalogo> {
  if (!usarTauri()) return simulacion.crearMoneda(data);
  return await invoke<MonedaCatalogo>('crear_moneda', { ...data });
}

export async function registrarTasa(data: RegistrarTasaRequest): Promise<TasaRegistrada> {
  if (!usarTauri()) return simulacion.registrarTasa(data);
  return await invoke<TasaRegistrada>('registrar_tasa', { ...data });
}

export async function eliminarTasa(tasa_id: string): Promise<void> {
  if (!usarTauri()) return simulacion.eliminarTasa(tasa_id);
  await invoke('eliminar_tasa', { tasa_id });
}

export async function listarTasas(): Promise<HistorialPar[]> {
  if (!usarTauri()) return simulacion.tasas.map((p) => ({ ...p, historial: [...p.historial] }));
  return await invoke<HistorialPar[]>('listar_tasas');
}

export async function obtenerMonedaBase(): Promise<string> {
  if (!usarTauri()) return simulacion.base;
  return await invoke<string>('obtener_moneda_base');
}

export async function cambiarMonedaBase(codigo: string): Promise<string> {
  if (!usarTauri()) return (simulacion.base = codigo);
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

// --- Simulación para el navegador: solo valida lo mínimo para probar la pantalla ---
const simulacion = {
  base: 'USD',
  monedas: [
    { codigo: 'VES', nombre: 'Bolívar', simbolo: 'Bs.', decimales: 2, de_fabrica: true },
    { codigo: 'USD', nombre: 'Dólar estadounidense', simbolo: '$', decimales: 2, de_fabrica: true },
    { codigo: 'EUR', nombre: 'Euro', simbolo: '€', decimales: 2, de_fabrica: true },
    { codigo: 'USDT', nombre: 'Tether', simbolo: 'USDT', decimales: 2, de_fabrica: true },
  ] as MonedaCatalogo[],
  tasas: [
    { par: 'USD→VES', historial: [{ id: 'sim-1', valor: '887.00', fecha: fechaDeHoy(), fuente: 'BCV' }] },
  ] as HistorialPar[],
  siguienteId: 2,

  crearMoneda(data: CrearMonedaRequest): MonedaCatalogo {
    const codigo = data.codigo.trim().toUpperCase();
    if (!/^[A-Z]{3,5}$/.test(codigo)) {
      throw { campo: 'codigo', mensaje: 'Debe tener de 3 a 5 letras (por ejemplo, COP).' };
    }
    if (this.monedas.some((m) => m.codigo === codigo)) {
      throw { campo: 'codigo', mensaje: `Ya existe una moneda con el código «${codigo}».` };
    }
    const moneda = { ...data, codigo, de_fabrica: false };
    this.monedas.push(moneda);
    return moneda;
  },

  registrarTasa(data: RegistrarTasaRequest): TasaRegistrada {
    if (data.origen === data.destino) {
      throw { campo: 'destino', mensaje: 'La moneda de destino debe ser distinta de la moneda de origen.' };
    }
    if (!data.fuente.trim()) throw { campo: 'fuente', mensaje: 'La fuente de la tasa es obligatoria.' };
    const par = `${data.origen}→${data.destino}`;
    const tasa = { id: `sim-${this.siguienteId++}`, valor: data.valor, fecha: data.fecha, fuente: data.fuente.trim() };
    const grupo = this.tasas.find((p) => p.par === par);
    if (grupo) grupo.historial.push(tasa);
    else this.tasas.push({ par, historial: [tasa] });
    return { ...tasa, par, origen: data.origen, destino: data.destino };
  },

  eliminarTasa(id: string): void {
    for (const grupo of this.tasas) grupo.historial = grupo.historial.filter((t) => t.id !== id);
    this.tasas = this.tasas.filter((p) => p.historial.length > 0);
  },
};
