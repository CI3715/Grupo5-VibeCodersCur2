// Los montos viajan como texto ("1250.50") y nunca se pasan por parseFloat:
// para compararlos o restarlos se convierten a unidades mínimas (centavos)
// con BigInt, igual que la aritmética decimal exacta del dominio.

/** Convierte "1250.5" a unidades mínimas (125050n con 2 decimales). Devuelve
 *  null si el texto no es un número o tiene más decimales que la moneda. */
export function aUnidades(texto: string, decimales: number): bigint | null {
  const limpio = texto.trim();
  const coincidencia = /^(-?)(\d+)(?:\.(\d*))?$/.exec(limpio);
  if (!coincidencia) return null;

  const [, signo, entera, fraccion = ''] = coincidencia;
  if (fraccion.length > decimales) return null;

  const unidades = BigInt(entera + fraccion.padEnd(decimales, '0'));
  return signo === '-' ? -unidades : unidades;
}

/** Inverso de `aUnidades`: 125050n con 2 decimales es "1250.50". */
export function deUnidades(unidades: bigint, decimales: number): string {
  const negativo = unidades < BigInt(0);
  const digitos = (negativo ? -unidades : unidades).toString().padStart(decimales + 1, '0');
  const entera = digitos.slice(0, digitos.length - decimales);
  const fraccion = digitos.slice(digitos.length - decimales);
  return `${negativo ? '-' : ''}${entera}${decimales > 0 ? `.${fraccion}` : ''}`;
}

/** Formato local para mostrar: "-1250.5" es "-1.250,50". */
export function formatearMonto(valor: string, decimales = 2): string {
  const str = String(valor ?? '').trim();
  if (!str) return decimales > 0 ? `0,${'0'.repeat(decimales)}` : '0';

  const negativo = str.startsWith('-');
  const [enteraRaw, decimalRaw = ''] = str.replace(/^[-+]/, '').split('.');
  const enteraFormateada = enteraRaw.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
  const decimalFormateada = decimalRaw.padEnd(decimales, '0').slice(0, decimales);

  return `${negativo ? '-' : ''}${enteraFormateada}${decimales > 0 ? `,${decimalFormateada}` : ''}`;
}

/** Fecha actual de Venezuela en ISO ("2026-10-22"), sin depender de la zona
 *  horaria configurada en el dispositivo ni de la fecha UTC. */
export function fechaDeHoy(): string {
  const partes = new Intl.DateTimeFormat('en', {
    timeZone: 'America/Caracas',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).formatToParts(new Date());
  const anio = partes.find((parte) => parte.type === 'year')?.value;
  const mes = partes.find((parte) => parte.type === 'month')?.value;
  const dia = partes.find((parte) => parte.type === 'day')?.value;

  if (!anio || !mes || !dia) {
    throw new Error('No se pudo determinar la fecha actual de Venezuela.');
  }

  return `${anio}-${mes}-${dia}`;
}
