import { invoke } from '@tauri-apps/api/core';
import { aUnidades, deUnidades } from '../utils/montos';
import {
  listarCategorias,
  crearCategoria,
  sugerirCategoria,
  type Categoria,
  type SugerenciaCategoria,
} from './categoriasService';

export {
  listarCategorias,
  crearCategoria,
  sugerirCategoria,
  type Categoria,
  type SugerenciaCategoria,
};

// --- Contrato con los comandos Tauri de la Entrega 3 (commands/movimientos.rs) ---
// Los errores llegan como `{ campo, mensaje }` con el campo que dicen los casos
// de uso: "tipo", "categoria", "monto", "fecha", "nombre"; "cuenta",
// "movimiento" y "general" se muestran arriba del formulario.

export type TipoMovimiento = 'ingreso' | 'gasto';

/** El gasto cruzó el umbral ("cerca") o el límite ("excedido"). No bloquea el registro. */
export interface AvisoPresupuesto {
  categoria_id: string;
  categoria: string;
  tipo: 'cerca' | 'excedido';
  gastado: string;
  limite: string;
  moneda: string;
  excedido?: string;
}

/** Movimiento recién registrado. El monto es positivo; el signo lo da `tipo`.
-  `saldo_negativo` es la advertencia del caso de uso: se registró igual. */
export interface MovimientoDto {
  id: string;
  cuenta_id: string;
  categoria_id: string;
  tipo: TipoMovimiento;
  monto: string;
  fecha: string;
  saldo_resultante: string;
  saldo_negativo: boolean;
  avisos?: AvisoPresupuesto[];
}

/** Ajuste creado al corregir. `diferencia` es su efecto en el saldo, con signo. */
export interface AjusteDto {
  id: string;
  cuenta_id: string;
  movimiento_original_id: string;
  monto_correcto: string;
  diferencia: string;
  fecha: string;
}

/** Fila del historial. `monto` ya trae el signo de su efecto en el saldo ("+800.00"). */
export interface MovimientoDetalle {
  id: string;
  fecha: string;
  tipo: TipoMovimiento | 'ajuste';
  categoria: string;
  nota: string | null;
  monto: string;
  corregido: boolean;
  es_ajuste: boolean;
  es_gasto_grupo?: boolean;
  origen?: string;
  movimiento_original_id: string | null;
}

export interface DetalleCuenta {
  id: string;
  nombre: string;
  tipo: string;
  moneda: string;
  saldo_actual: string;
  saldo_inicial: string;
  total_ingresos: string;
  total_gastos: string;
  total_ajustes: string;
  /** Más reciente primero. */
  movimientos: MovimientoDetalle[];
}

export interface RegistrarMovimientoRequest {
  cuenta_id: string;
  tipo: TipoMovimiento;
  categoria_id: string;
  monto: string;
  fecha: string;
  nota?: string;
}

export interface CorregirMovimientoRequest {
  movimiento_id: string;
  monto_correcto: string;
}

export interface CrearCategoriaRequest {
  nombre: string;
  tipo: TipoMovimiento;
}

/** Error de un comando: `campo` es el del formulario o "general". */
export interface ErrorCampo {
  campo: string;
  mensaje: string;
}

/** Normaliza lo que llega al `catch` de `invoke` a `{ campo, mensaje }`. */
export function aErrorCampo(err: unknown): ErrorCampo {
  if (err && typeof err === 'object' && 'campo' in err) {
    const { campo, mensaje } = err as ErrorCampo;
    return { campo, mensaje: mensaje || 'Revisa este campo.' };
  }
  return { campo: 'general', mensaje: 'Ocurrió un error inesperado. Intenta de nuevo.' };
}

/** Monto vigente de un movimiento original: su monto más los ajustes que
-  lo corrigieron. Es el monto del que parte la próxima corrección. */
export function montoVigente(original: MovimientoDetalle, movimientos: MovimientoDetalle[], decimales: number): string {
  const sinSigno = (texto: string) => aUnidades(texto.replace(/^\+/, ''), decimales) ?? BigInt(0);
  let vigente = sinSigno(original.monto);
  if (vigente < BigInt(0)) vigente = -vigente;
  for (const ajuste of movimientos) {
    if (ajuste.es_ajuste && ajuste.movimiento_original_id === original.id) {
      // El ajuste trae su efecto en el saldo: en un gasto, un efecto negativo es un gasto mayor.
      const efecto = sinSigno(ajuste.monto);
      vigente += original.tipo === 'gasto' ? -efecto : efecto;
    }
  }
  return deUnidades(vigente, decimales);
}

export async function registrarMovimiento(data: RegistrarMovimientoRequest): Promise<MovimientoDto> {
  return await invoke<MovimientoDto>('registrar_movimiento', { ...data, nota: data.nota || null });
}

/** Devuelve el ajuste creado (el original nunca se modifica). */
export async function corregirMovimiento(data: CorregirMovimientoRequest): Promise<AjusteDto> {
  return await invoke<AjusteDto>('corregir_movimiento', { ...data });
}

export async function obtenerDetalleCuenta(cuentaId: string): Promise<DetalleCuenta> {
  return await invoke<DetalleCuenta>('detalle_cuenta', { cuenta_id: cuentaId });
}
