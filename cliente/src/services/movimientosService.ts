import { invoke } from '@tauri-apps/api/core';
import { aUnidades, deUnidades, fechaDeHoy } from '../utils/montos';

// --- Contrato con los comandos Tauri de la Entrega 3 ---
// Los nombres de los campos siguen a los del dominio (`ErrorMovimiento::campo()`
// y `ErrorCategoria::campo()`), así el error `{ campo, mensaje }` que devuelve
// cada comando cae directo junto al campo del formulario.

export type TipoMovimiento = 'ingreso' | 'gasto';

export interface Categoria {
  id: string;
  nombre: string;
  tipo: TipoMovimiento;
}

export interface MovimientoDto {
  id: string;
  cuenta_id: string;
  categoria_id: string;
  tipo: TipoMovimiento;
  /** Positivo en un original; en un ajuste es la diferencia y puede ser negativo. */
  monto: string;
  fecha: string;
  /** Id del original si este movimiento es un ajuste. */
  ajusta_a: string | null;
}

export interface RegistrarMovimientoRequest {
  cuenta_id: string;
  tipo: TipoMovimiento;
  categoria_id: string;
  monto: string;
  fecha: string;
}

export interface CorregirMovimientoRequest {
  cuenta_id: string;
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

// Mientras Daniela no tenga los casos de uso, los comandos no existen en
// Tauri: se usan los datos de mentira incluso dentro de la app. Pasar a
// true al conectar `registrar_movimiento`, `corregir_movimiento`,
// `crear_categoria` y `listar_categorias`.
const COMANDOS_LISTOS = false;

function usarTauri(): boolean {
  return COMANDOS_LISTOS && typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Normaliza lo que llega al `catch` de `invoke` a `{ campo, mensaje }`. */
export function aErrorCampo(err: unknown): ErrorCampo {
  if (err && typeof err === 'object' && 'campo' in err) {
    const { campo, mensaje } = err as ErrorCampo;
    return { campo, mensaje: mensaje || 'Revisa este campo.' };
  }
  return { campo: 'general', mensaje: 'Ocurrió un error inesperado. Intenta de nuevo.' };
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
  return await invoke<MovimientoDto>('registrar_movimiento', { ...data });
}

/** Devuelve el ajuste creado (el original nunca se modifica). */
export async function corregirMovimiento(data: CorregirMovimientoRequest): Promise<MovimientoDto> {
  if (!usarTauri()) {
    await esperar(300);
    return simulacion.corregir(data);
  }
  return await invoke<MovimientoDto>('corregir_movimiento', { ...data });
}

// --- Datos de mentira: imitan las validaciones del dominio ---

function esperar(ms: number) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// Todas las monedas del catálogo actual usan 2 decimales.
const DECIMALES_SIMULACION = 2;

const simulacion = {
  categorias: [
    { id: 'cat-sueldo', nombre: 'Sueldo', tipo: 'ingreso' },
    { id: 'cat-otros-ingresos', nombre: 'Otros ingresos', tipo: 'ingreso' },
    { id: 'cat-comida', nombre: 'Comida', tipo: 'gasto' },
    { id: 'cat-transporte', nombre: 'Transporte', tipo: 'gasto' },
    { id: 'cat-servicios', nombre: 'Servicios', tipo: 'gasto' },
    { id: 'cat-otros-gastos', nombre: 'Otros gastos', tipo: 'gasto' },
  ] as Categoria[],
  movimientos: [] as MovimientoDto[],
  corregidos: new Set<string>(),

  crearCategoria({ nombre, tipo }: CrearCategoriaRequest): Categoria {
    const limpio = nombre.trim();
    if (!limpio) {
      throw { campo: 'nombre', mensaje: 'El nombre de la categoría no puede estar vacío.' };
    }
    const repetida = this.categorias.some(
      (c) => c.tipo === tipo && c.nombre.toLocaleLowerCase() === limpio.toLocaleLowerCase(),
    );
    if (repetida) {
      throw { campo: 'nombre', mensaje: `Ya existe una categoría de ${tipo} llamada «${limpio}».` };
    }
    const categoria: Categoria = { id: crypto.randomUUID(), nombre: limpio, tipo };
    this.categorias.push(categoria);
    return categoria;
  },

  registrar(data: RegistrarMovimientoRequest): MovimientoDto {
    const categoria = this.categorias.find((c) => c.id === data.categoria_id);
    if (!categoria) {
      throw { campo: 'categoria_id', mensaje: 'Elige una categoría.' };
    }
    if (categoria.tipo !== data.tipo) {
      throw {
        campo: 'categoria_id',
        mensaje: `La categoría «${categoria.nombre}» es de tipo ${categoria.tipo}, pero el movimiento es de tipo ${data.tipo}.`,
      };
    }
    const monto = montoPositivo(data.monto);
    if (!data.fecha) {
      throw { campo: 'fecha', mensaje: 'Elige una fecha.' };
    }
    if (data.fecha > fechaDeHoy()) {
      throw { campo: 'fecha', mensaje: 'La fecha no puede ser futura.' };
    }

    const movimiento: MovimientoDto = {
      id: crypto.randomUUID(),
      cuenta_id: data.cuenta_id,
      categoria_id: data.categoria_id,
      tipo: data.tipo,
      monto: deUnidades(monto, DECIMALES_SIMULACION),
      fecha: data.fecha,
      ajusta_a: null,
    };
    this.movimientos.push(movimiento);
    return movimiento;
  },

  corregir(data: CorregirMovimientoRequest): MovimientoDto {
    const original = this.movimientos.find((m) => m.id === data.movimiento_id);
    if (!original || original.cuenta_id !== data.cuenta_id) {
      throw { campo: 'general', mensaje: 'El movimiento no existe en esta cuenta.' };
    }
    if (original.ajusta_a) {
      throw { campo: 'movimiento_id', mensaje: 'Un ajuste no se puede volver a corregir.' };
    }
    if (this.corregidos.has(original.id)) {
      throw { campo: 'movimiento_id', mensaje: 'Este movimiento ya fue corregido.' };
    }
    // El dominio reporta los errores del monto corregido con campo "monto".
    const correcto = montoPositivo(data.monto_correcto);
    const diferencia = correcto - (aUnidades(original.monto, DECIMALES_SIMULACION) ?? BigInt(0));

    const ajuste: MovimientoDto = {
      ...original,
      id: crypto.randomUUID(),
      monto: deUnidades(diferencia, DECIMALES_SIMULACION),
      fecha: fechaDeHoy(),
      ajusta_a: original.id,
    };
    this.movimientos.push(ajuste);
    this.corregidos.add(original.id);
    return ajuste;
  },
};

function montoPositivo(texto: string): bigint {
  const unidades = aUnidades(texto, DECIMALES_SIMULACION);
  if (unidades === null) {
    throw {
      campo: 'monto',
      mensaje: `Escribe un número con hasta ${DECIMALES_SIMULACION} decimales, por ejemplo 50.00.`,
    };
  }
  if (unidades <= BigInt(0)) {
    throw { campo: 'monto', mensaje: 'El monto debe ser mayor que cero.' };
  }
  return unidades;
}
