import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join, resolve } from 'node:path';

const raiz = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const leerJson = (ruta) => JSON.parse(readFileSync(join(raiz, ruta), 'utf8'));

const packageVersion = leerJson('cliente/package.json').version;
const tauriVersion = leerJson('cliente/src-tauri/tauri.conf.json').version;
const cargo = readFileSync(join(raiz, 'cliente/src-tauri/Cargo.toml'), 'utf8');
const seccionPaquete = cargo.split(/(?=^\[)/m).find((seccion) => seccion.startsWith('[package]'));
const cargoVersion = seccionPaquete?.match(/^version\s*=\s*"([^"]+)"/m)?.[1];

if (!cargoVersion) {
  console.error('No se encontró [package].version en cliente/src-tauri/Cargo.toml');
  process.exit(1);
}

const versiones = [packageVersion, tauriVersion, cargoVersion];
if (versiones.some((v) => v !== versiones[0])) {
  console.error('Las versiones no coinciden:', {
    'cliente/package.json': packageVersion,
    'cliente/src-tauri/tauri.conf.json': tauriVersion,
    'cliente/src-tauri/Cargo.toml': cargoVersion,
  });
  process.exit(1);
}

const etiqueta = process.env.RELEASE_TAG?.trim();
if (etiqueta) {
  if (!/^v\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(etiqueta)) {
    console.error(`Formato de etiqueta inválido: ${etiqueta}. Ejemplo: v1.0.0`);
    process.exit(1);
  }
  if (etiqueta !== `v${packageVersion}`) {
    console.error(`Etiqueta ${etiqueta} distinta a versión v${packageVersion}`);
    process.exit(1);
  }
}

console.log(`Versiones coincidentes: ${packageVersion}${etiqueta ? ` (etiqueta ${etiqueta})` : ''}`);
