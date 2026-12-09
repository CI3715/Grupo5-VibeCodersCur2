// Genera THIRD-PARTY-NOTICES (RNF-22, ADR 0006). Uso: node scripts/generar-third-party-notices.mjs [--verificar]
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

import { paquetesDeProduccion, soloCompilacion } from './verificar-licencias-npm.mjs';

const RAIZ = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ARCHIVO = path.join(RAIZ, 'THIRD-PARTY-NOTICES');
const LINEA = '='.repeat(80);

const ENCABEZADO = `THIRD-PARTY-NOTICES - Cuentas Claras

Cuentas Claras se distribuye bajo la licencia MIT (ver LICENSE). Los
instaladores incluyen componentes de terceros con sus propias licencias,
que se reproducen abajo.

Este archivo se genera con "node scripts/generar-third-party-notices.mjs"
y no se edita a mano: el CI falla si queda desactualizado.

  1. Crates de Rust de la aplicación (Windows x64, Linux x64 y Android ARM64)
  2. Bibliotecas nativas compiladas dentro de la aplicación
  3. Paquetes de npm de la interfaz
  4. Bibliotecas de Android (Java y Kotlin) dentro del .apk
`;

const SQLITE = `SQLite no tiene licencia: su código está en el dominio público. En lugar
de un aviso legal, el código fuente trae esta bendición:

    May you do good and not evil.
    May you find forgiveness for yourself and forgive others.
    May you share freely, never taking more than you give.`;

// Codigo C dentro del binario; cargo-about solo ve la licencia del crate que lo trae
const NATIVAS = [
  {
    nombre: 'libgit2',
    crate: 'libgit2-sys',
    plataformas: 'Windows, Linux y Android',
    licencia: 'GPL-2.0 con excepción de enlace: permite distribuirla enlazada dentro de otro programa sin las restricciones de la GPL. El texto incluye también las licencias de las bibliotecas que libgit2 trae consigo.',
    archivo: 'libgit2/COPYING',
  },
  {
    nombre: 'OpenSSL',
    crate: 'openssl-src',
    plataformas: 'Linux y Android',
    licencia: 'Apache-2.0',
    archivo: 'openssl/LICENSE.txt',
  },
  {
    nombre: 'zlib',
    crate: 'libz-sys',
    plataformas: 'Windows; en Linux solo si el sistema no tiene zlib; en Android se usa la del sistema',
    licencia: 'Zlib',
    archivo: 'src/zlib/LICENSE',
  },
  {
    nombre: 'SQLite',
    crate: 'libsqlite3-sys',
    plataformas: 'Windows, Linux y Android',
    licencia: 'dominio público',
    texto: SQLITE,
  },
  {
    nombre: 'Cargador de WebView2 (WebView2LoaderStatic.lib)',
    crate: 'webview2-com-sys',
    plataformas: 'Windows',
    licencia: 'licencia tipo BSD de Microsoft. El crate no trae el texto; se copió del paquete NuGet Microsoft.Web.WebView2.',
    propio: 'scripts/licencias/microsoft-webview2.txt',
  },
];

// Bibliotecas Java del .apk (Gradle); ni cargo-about ni license-checker las ven.
// Las piden la biblioteca Android de tauri, tauri-plugin-opener y la plantilla de "tauri android init"
const ANDROID = [
  'androidx.activity:activity-ktx',
  'androidx.appcompat:appcompat',
  'androidx.browser:browser',
  'androidx.core:core-ktx',
  'androidx.lifecycle:lifecycle-process',
  'androidx.webkit:webkit',
  'com.google.android.material:material',
  'org.jetbrains.kotlin:kotlin-stdlib',
  'com.fasterxml.jackson.core:jackson-databind, jackson-core y jackson-annotations 2.15.3',
  'com.fasterxml.jackson.datatype:jackson-datatype-json-org 2.15.3',
];

function seccion(titulo) {
  return `\n${LINEA}\n${titulo}\n${LINEA}\n`;
}

/** Texto uniforme: saltos de linea \n y sin espacios al final. */
function limpiar(texto) {
  return texto
    .replace(/\r\n?/g, '\n')
    .split('\n')
    .map((linea) => linea.trimEnd())
    .join('\n')
    .trim();
}

function crates() {
  return execFileSync(
    'cargo',
    ['about', 'generate', '--frozen', '--fail', '--config', 'about.toml', '--manifest-path', 'cliente/src-tauri/Cargo.toml', 'about.hbs'],
    { cwd: RAIZ, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 },
  );
}

/** Carpeta y version de cada crate del Cargo.lock. */
function fuentesDeCrates() {
  const metadatos = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--manifest-path', 'cliente/src-tauri/Cargo.toml'], {
      cwd: RAIZ,
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  return new Map(metadatos.packages.map((p) => [p.name, { version: p.version, carpeta: path.dirname(p.manifest_path) }]));
}

function nativas() {
  const fuentes = fuentesDeCrates();
  return NATIVAS.map(({ nombre, crate, plataformas, licencia, archivo, propio, texto }) => {
    const fuente = fuentes.get(crate);
    if (!fuente) throw new Error(`${crate} ya no esta en el Cargo.lock: revisa NATIVAS`);
    const contenido = texto ?? readFileSync(propio ? path.join(RAIZ, propio) : path.join(fuente.carpeta, archivo), 'utf8');
    return `${nombre}\nIncluida por: ${crate} ${fuente.version}\nInstaladores: ${plataformas}\nLicencia: ${licencia}\n\n${limpiar(contenido)}\n`;
  }).join(`\n${'-'.repeat(80)}\n\n`);
}

/** Todas son Apache-2.0: va el texto una vez y el NOTICE de Jackson, que la licencia exige. */
function bibliotecasAndroid() {
  const tauri = fuentesDeCrates().get('tauri');
  const apache = readFileSync(path.join(tauri.carpeta, 'LICENSE-APACHE-2.0'), 'utf8');
  const jackson = readFileSync(path.join(RAIZ, 'scripts/licencias/jackson-2.15.3.txt'), 'utf8');
  return [
    `Instaladores: Android\nLicencia: Apache-2.0, igual que las bibliotecas de AndroidX y Kotlin que Gradle\nagrega como dependencias de estas.\nUsado por:\n${ANDROID.map((b) => `  ${b}`).join('\n')}\n\n${limpiar(apache)}\n`,
    `Avisos de Jackson (NOTICE de jackson-core 2.15.3, que incluye FastDoubleParser y bigint)\n\n${limpiar(jackson)}\n`,
  ].join(`\n${'-'.repeat(80)}\n\n`);
}

/** Paquetes que llegan al instalador, agrupados por texto de licencia identico. */
function paquetesNpm() {
  const grupos = new Map();
  const paquetes = Object.entries(paquetesDeProduccion())
    .filter(([paquete]) => !soloCompilacion(paquete))
    .sort(([a], [b]) => a.localeCompare(b, 'en'));

  for (const [paquete, datos] of paquetes) {
    const licencia = [datos.licenses].flat().join(' AND ');
    const archivo = datos.licenseFile;
    const texto =
      archivo && /licen[cs]e|copying/i.test(path.basename(archivo))
        ? limpiar(readFileSync(archivo, 'utf8'))
        : `El paquete no incluye un archivo de licencia; su package.json declara ${licencia}.`;
    const clave = `${licencia}\n${texto}`;
    if (!grupos.has(clave)) grupos.set(clave, { licencia, texto, paquetes: [] });
    grupos.get(clave).paquetes.push(datos.repository ? `${paquete} (${datos.repository})` : paquete);
  }

  return [...grupos.values()]
    .map(({ licencia, texto, paquetes }) => `${licencia}\nUsado por:\n${paquetes.map((p) => `  ${p}`).join('\n')}\n\n${texto}\n`)
    .join(`\n${'-'.repeat(80)}\n\n`);
}

function generar() {
  return limpiar(
    [
      ENCABEZADO,
      seccion('1. Crates de Rust de la aplicación'),
      crates(),
      seccion('2. Bibliotecas nativas compiladas dentro de la aplicación'),
      nativas(),
      seccion('3. Paquetes de npm de la interfaz'),
      paquetesNpm(),
      seccion('4. Bibliotecas de Android (Java y Kotlin) dentro del .apk'),
      bibliotecasAndroid(),
    ].join('\n'),
  ) + '\n';
}

const contenido = generar();
if (process.argv.includes('--verificar')) {
  const actual = existsSync(ARCHIVO) ? readFileSync(ARCHIVO, 'utf8').replace(/\r\n/g, '\n') : '';
  if (actual !== contenido) {
    console.error('THIRD-PARTY-NOTICES esta desactualizado: corre "node scripts/generar-third-party-notices.mjs" y agrega el resultado.');
    process.exit(1);
  }
  console.log('THIRD-PARTY-NOTICES esta al dia.');
} else {
  writeFileSync(ARCHIVO, contenido);
  console.log(`THIRD-PARTY-NOTICES generado (${contenido.split('\n').length} lineas).`);
}
