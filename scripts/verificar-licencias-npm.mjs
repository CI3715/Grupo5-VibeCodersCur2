// Licencias de npm compatibles con MIT (ADR 0006, Guia 2.5). Uso: node scripts/verificar-licencias-npm.mjs
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

// Misma lista que deny.toml
export const PERMITIDAS = new Set([
  'MIT',
  'Apache-2.0',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'ISC',
  'Zlib',
  'Unicode-3.0',
  'Unlicense',
  '0BSD',
  'BSL-1.0',
  'MPL-2.0',
]);

// Solo se usan al compilar con Next; no llegan al instalador (ADR 0006)
export const SOLO_COMPILACION = [
  { prefijo: '@img/sharp-', motivo: 'optimizador de imagenes de Next; la app es un export estatico sin optimizar imagenes' },
  { prefijo: 'sharp@', motivo: 'optimizador de imagenes de Next; la app es un export estatico sin optimizar imagenes' },
  { prefijo: '@next/safe-image-optimization-', motivo: 'optimizador de imagenes de Next; la app es un export estatico sin optimizar imagenes' },
  { prefijo: '@next/swc-', motivo: 'compilador de Next, distinto en cada plataforma' },
  { prefijo: 'caniuse-lite@', motivo: 'datos de navegadores que Next consulta al compilar' },
];

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/** Paquetes de produccion de cliente/ como los da license-checker: { "nombre@version": { licenses, ... } }. */
export function paquetesDeProduccion() {
  const salida = execFileSync(
    'npx',
    ['--yes', 'license-checker@25.0.1', '--production', '--json', '--excludePrivatePackages', '--start', 'cliente'],
    { cwd: RAIZ, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, shell: process.platform === 'win32' },
  );
  return JSON.parse(salida);
}

export function soloCompilacion(paquete) {
  return SOLO_COMPILACION.find(({ prefijo }) => paquete.startsWith(prefijo));
}

/** true si la expresion SPDX ("MIT", "(MIT OR Apache-2.0)", "MIT AND ISC") es compatible. */
export function licenciaPermitida(licencias) {
  // Un "*" final es una licencia adivinada por license-checker: se revisa a mano
  const expresion = [licencias].flat().join(' AND ').replace(/[()]/g, ' ');
  if (expresion.includes('*')) return false;
  return expresion
    .split(/\s+OR\s+/)
    .some((alternativa) => alternativa.split(/\s+AND\s+/).every((l) => PERMITIDAS.has(l.trim())));
}

function main() {
  const paquetes = paquetesDeProduccion();
  const rechazados = [];
  const excluidos = [];
  for (const [paquete, datos] of Object.entries(paquetes)) {
    const excluido = soloCompilacion(paquete);
    if (excluido) excluidos.push(`${paquete} (${datos.licenses}): ${excluido.motivo}`);
    else if (!licenciaPermitida(datos.licenses)) rechazados.push(`${paquete}: ${datos.licenses}`);
  }

  console.log(`${Object.keys(paquetes).length} paquetes de produccion revisados.`);
  if (excluidos.length) console.log(`Excluidos por usarse solo al compilar:\n  ${excluidos.join('\n  ')}`);
  if (rechazados.length) {
    console.error(`Licencias no compatibles con MIT (ADR 0006):\n  ${rechazados.join('\n  ')}`);
    process.exit(1);
  }
  console.log('Todas las licencias son compatibles con MIT.');
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
