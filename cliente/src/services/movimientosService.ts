import { invoke } from '@tauri-apps/api/core';
import { aUnidades, deUnidades, fechaDeHoy } from '../utils/montos';

// --- Contrato con los comandos Tauri de la Entrega 3 (commands/movimientos.rs) ---
// Los errores llegan como `{ campo, mensaje }` con el campo que dicen los casos
// de uso: "tipo", "categoria", "monto", "fecha", "nombre"; "cuenta",
// "movimiento" y "general" se muestran arriba del formulario.

export type TipoMovimiento = 'ingreso' | 'gasto';

export interface Categoria {
  id: string;
  nombre: string;
  tipo: TipoMovimiento;
}

/** Movimiento recién registrado. El monto es positivo; el signo lo da `tipo`.
 *  `saldo_negativo` es la advertencia del caso de uso: se registró igual. */
export interface MovimientoDto {
  id: string;
  cuenta_id: string;
  categoria_id: string;
  tipo: TipoMovimiento;
  monto: string;
  fecha: string;
  saldo_resultante: string;
  saldo_negativo: boolean;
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

// Fuera de Tauri (`npm run dev` en el navegador) se usan datos de mentira.
function usarTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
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
 *  lo corrigieron. Es el monto del que parte la próxima corrección. */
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

export async function listarCategorias(): Promise<Categoria[]> {
  if (!usarTauri()) {
    await esperar(200);
    return [...simulacion.categorias];
  }
  return await invoke<Categoria[]>('listar_categorias');
}

export async function crearCategoria(data: CrearCategoriaRequest): Promise<Categoria> {
  if (!usarTauri()) {
    await esperar(300);
    return simulacion.crearCategoria(data);
  }
  return await invoke<Categoria>('crear_categoria', { ...data });
}

export async function registrarMovimiento(data: RegistrarMovimientoRequest): Promise<MovimientoDto> {
  if (!usarTauri()) {
    await esperar(300);
    return simulacion.registrar(data);
  }
  return await invoke<MovimientoDto>('registrar_movimiento', { ...data, nota: data.nota || null });
}

/** Devuelve el ajuste creado (el original nunca se modifica). */
export async function corregirMovimiento(data: CorregirMovimientoRequest): Promise<AjusteDto> {
  if (!usarTauri()) {
    await esperar(300);
    return simulacion.corregir(data);
  }
  return await invoke<AjusteDto>('corregir_movimiento', { ...data });
}

export async function obtenerDetalleCuenta(cuentaId: string): Promise<DetalleCuenta> {
  if (!usarTauri()) {
    await esperar(300);
    return simulacion.detalle(cuentaId);
  }
  return await invoke<DetalleCuenta>('detalle_cuenta', { cuenta_id: cuentaId });
}

// --- Datos de mentira: imitan las validaciones de los casos de uso ---

function esperar(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// Todas las monedas del catálogo actual usan 2 decimales.
const DECIMALES_SIMULACION = 2;

interface MovimientoSimulado extends Omit<MovimientoDto, 'saldo_resultante' | 'saldo_negativo'> {
  nota: string | null;
}

const simulacion = {
  // Mismos ids que `categorias_de_fabrica` en crates/aplicacion.
  categorias: [
    { id: 'cat-alimentacion', nombre: 'Alimentación', tipo: 'gasto' },
    { id: 'cat-transporte', nombre: 'Transporte', tipo: 'gasto' },
    { id: 'cat-servicios', nombre: 'Servicios', tipo: 'gasto' },
    { id: 'cat-salud', nombre: 'Salud', tipo: 'gasto' },
    { id: 'cat-educacion', nombre: 'Educación', tipo: 'gasto' },
    { id: 'cat-entretenimiento', nombre: 'Entretenimiento', tipo: 'gasto' },
    { id: 'cat-otros-gastos', nombre: 'Otros gastos', tipo: 'gasto' },
    { id: 'cat-salario', nombre: 'Salario', tipo: 'ingreso' },
    { id: 'cat-ventas', nombre: 'Ventas', tipo: 'ingreso' },
    { id: 'cat-regalos', nombre: 'Regalos', tipo: 'ingreso' },
    { id: 'cat-otros-ingresos', nombre: 'Otros ingresos', tipo: 'ingreso' },
  ] as Categoria[],
  movimientos: [
    {
    id: 'mov-grupo-demo-1',
    cuenta_id: 'cta-1',
    categoria_id: 'cat-alimentacion',
    tipo: 'gasto',
    monto: '33.33',
    fecha: '2026-11-20',
    nota: 'Grupo · Viaje a Mérida — Almuerzo en el páramo',
  },
  ] as MovimientoSimulado[],
  ajustes: [] as AjusteDto[],

  crearCategoria({ nombre, tipo }: CrearCategoriaRequest): Categoria {
    const limpio = nombre.trim();
    if (!limpio) {
      throw { campo: 'nombre', mensaje: 'El nombre de la categoría no puede estar vacío.' };
    }
    const repetida = this.categorias.some(
      (c) => c.tipo === tipo && c.nombre.toLocaleLowerCase() === limpio.toLocaleLowerCase(),
    );
    if (repetida) {
      throw { campo: 'nombre', mensaje: `Ya tienes una categoría de este tipo llamada «${limpio}».` };
    }
    const categoria: Categoria = { id: crypto.randomUUID(), nombre: limpio, tipo };
    this.categorias.push(categoria);
    return categoria;
  },

  registrar(data: RegistrarMovimientoRequest): MovimientoDto {
    const categoria = this.categorias.find((c) => c.id === data.categoria_id);
    if (!categoria) {
      throw { campo: 'categoria', mensaje: 'Elige una categoría.' };
    }
    const monto = montoValido(data.monto);
    if (monto <= BigInt(0)) {
      throw { campo: 'monto', mensaje: 'El monto debe ser mayor que cero.' };
    }
    if (!/^\d{4}-\d{2}-\d{2}$/.test(data.fecha)) {
      throw { campo: 'fecha', mensaje: `«${data.fecha}» no es una fecha válida.` };
    }
    if (data.fecha > fechaDeHoy()) {
      throw { campo: 'fecha', mensaje: 'La fecha no puede ser posterior a hoy.' };
    }
    if (categoria.tipo !== data.tipo) {
      throw {
        campo: 'categoria',
        mensaje: `La categoría «${categoria.nombre}» no corresponde a este tipo de movimiento.`,
      };
    }

    const movimiento: MovimientoSimulado = {
      id: crypto.randomUUID(),
      cuenta_id: data.cuenta_id,
      categoria_id: data.categoria_id,
      tipo: data.tipo,
      monto: deUnidades(monto, DECIMALES_SIMULACION),
      fecha: data.fecha,
      nota: data.nota?.trim() || null,
    };
    this.movimientos.push(movimiento);
    // Sin backend no hay saldo inicial: el saldo resultante es el de los movimientos simulados.
    const saldo = aUnidades(this.detalle(data.cuenta_id).saldo_actual, DECIMALES_SIMULACION) ?? BigInt(0);
    return {
      ...movimiento,
      saldo_resultante: deUnidades(saldo, DECIMALES_SIMULACION),
      saldo_negativo: saldo < BigInt(0),
    };
  },

  corregir(data: CorregirMovimientoRequest): AjusteDto {
    const original = this.movimientos.find((m) => m.id === data.movimiento_id);
    if (!original) {
      throw {
        campo: 'movimiento',
        mensaje: 'Este movimiento no existe o es un ajuste, que no se puede corregir.',
      };
    }
    if (original.nota?.startsWith('Grupo ·')) {
      throw {
        campo: 'movimiento',
        mensaje: 'Los movimientos de grupo no se pueden corregir desde el libro.',
      };
    }
    const correcto = montoValido(data.monto_correcto);
    if (correcto < BigInt(0)) {
      throw { campo: 'monto', mensaje: 'El monto debe ser mayor que cero.' };
    }
    // Igual que el dominio: parte del monto vigente (original + ajustes anteriores).
    const signo = original.tipo === 'gasto' ? BigInt(-1) : BigInt(1);
    let vigente = montoValido(original.monto);
    for (const a of this.ajustes.filter((a) => a.movimiento_original_id === original.id)) {
      vigente += signo * montoValido(a.diferencia);
    }
    const cambio = correcto - vigente;
    if (cambio === BigInt(0)) {
      throw { campo: 'monto', mensaje: 'El monto corregido es igual al actual.' };
    }

    const ajuste: AjusteDto = {
      id: crypto.randomUUID(),
      cuenta_id: original.cuenta_id,
      movimiento_original_id: original.id,
      monto_correcto: deUnidades(correcto, DECIMALES_SIMULACION),
      diferencia: deUnidades(signo * cambio, DECIMALES_SIMULACION),
      fecha: original.fecha,
    };
    this.ajustes.push(ajuste);
    return ajuste;
  },

  detalle(cuentaId: string): DetalleCuenta {
    const nombreCategoria = (id: string) => this.categorias.find((c) => c.id === id)?.nombre ?? id;
    const conSigno = (u: bigint) => (u < BigInt(0) ? '' : '+') + deUnidades(u, DECIMALES_SIMULACION);
    const cero = BigInt(0);
    let ingresos = cero;
    let gastos = cero;
    let ajustes = cero;
    const filas: MovimientoDetalle[] = [];

    for (const m of this.movimientos.filter((m) => m.cuenta_id === cuentaId)) {
      const monto = montoValido(m.monto);
      if (m.tipo === 'ingreso') ingresos += monto;
      else gastos += monto;
      filas.push({
        id: m.id,
        fecha: m.fecha,
        tipo: m.tipo,
        categoria: nombreCategoria(m.categoria_id),
        nota: m.nota,
        monto: conSigno(m.tipo === 'ingreso' ? monto : -monto),
        corregido: this.ajustes.some((a) => a.movimiento_original_id === m.id),
        es_ajuste: false,
        movimiento_original_id: null,
      });
    }
    for (const a of this.ajustes.filter((a) => a.cuenta_id === cuentaId)) {
      const diferencia = montoValido(a.diferencia);
      ajustes += diferencia;
      const original = this.movimientos.find((m) => m.id === a.movimiento_original_id);
      filas.push({
        id: a.id,
        fecha: a.fecha,
        tipo: 'ajuste',
        categoria: original ? nombreCategoria(original.categoria_id) : 'Ajuste',
        nota: null,
        monto: conSigno(diferencia),
        corregido: false,
        es_ajuste: true,
        movimiento_original_id: a.movimiento_original_id,
      });
    }
    filas.sort((a, b) => b.fecha.localeCompare(a.fecha));

    // Sin backend no hay saldo inicial real: se simula en cero.
    const saldo = ingresos - gastos + ajustes;
    return {
      id: cuentaId,
      nombre: 'Cuenta de prueba',
      tipo: 'efectivo',
      moneda: 'USD',
      saldo_actual: deUnidades(saldo, DECIMALES_SIMULACION),
      saldo_inicial: deUnidades(cero, DECIMALES_SIMULACION),
      total_ingresos: deUnidades(ingresos, DECIMALES_SIMULACION),
      total_gastos: deUnidades(gastos, DECIMALES_SIMULACION),
      total_ajustes: deUnidades(ajustes, DECIMALES_SIMULACION),
      movimientos: filas,
    };
  },
};

function montoValido(texto: string): bigint {
  const unidades = aUnidades(texto, DECIMALES_SIMULACION);
  if (unidades === null) {
    throw {
      campo: 'monto',
      mensaje: `Escribe un número con hasta ${DECIMALES_SIMULACION} decimales, por ejemplo 50.00.`,
    };
  }
  return unidades;
}
