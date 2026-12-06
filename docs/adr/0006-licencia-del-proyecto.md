# ADR 0006: Licencia MIT para todo el repositorio

- **Estado:** aceptada
- **Fecha:** 2026-12-06

## Contexto

La Entrega 10 publica instaladores en un Release de GitHub y pide adjuntar `LICENSE` y `THIRD-PARTY-NOTICES`, con un chequeo de compatibilidad de licencias en el CI. Hasta ahora el repositorio no tenía licencia: `cliente/src-tauri/Cargo.toml` decía `license = ""` y ningún otro manifiesto la declaraba. Sin licencia, nadie fuera del equipo tiene permiso legal de usar, copiar ni modificar el código, aunque el repositorio sea público.

La licencia tiene que ser compatible con lo que la app incluye. Revisamos las dependencias el 2026-12-06:

- **Rust** (`cargo metadata`, todo el workspace): casi todas son MIT, Apache-2.0 o las dos. Aparecen además BSD, ISC, Zlib, Unicode-3.0 y Unlicense, todas permisivas. Las únicas con copyleft son 5 crates MPL-2.0 (`cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext`), que llegan por Tauri. MPL-2.0 es copyleft por archivo: obliga a publicar los cambios que hagamos a esos archivos, no a nuestro código. No los modificamos.
- **npm** (`license-checker --production`): MIT, Apache-2.0, ISC y BSD. `@img/sharp-*` (LGPL-3.0) y `caniuse-lite` (CC-BY-4.0) solo se usan al compilar con Next: la app es un export estático (`output: "export"`, imágenes sin optimizar) y ninguno de los dos termina dentro del instalador.

## Decisión

Todo el repositorio va bajo **MIT**: la app, los crates, el servidor y la documentación.

- `LICENSE` en la raíz, con el aviso a nombre de "Grupo 5 VibeCoders (CI3715)".
- `license = "MIT"` en `[workspace.package]` de `Cargo.toml`; cada crate lo hereda con `license.workspace = true`.
- `"license": "MIT"` en `cliente/package.json`.

## Alternativas consideradas

- **Apache-2.0:** igual de compatible y agrega una concesión explícita de patentes. Para un proyecto de curso sin patentes de por medio esa cláusula no aporta nada, y el texto es mucho más largo.
- **MIT o Apache-2.0 (dual):** es lo habitual en crates que se publican en crates.io para que otros proyectos elijan. Nosotros no publicamos crates, así que solo duplica el papeleo.
- **GPL-3.0:** obligaría a quien redistribuya la app a publicar su código. No hay motivo para imponerlo, y complicaría el chequeo de compatibilidad sin ganar nada.

## Consecuencias

- Cualquiera puede usar, copiar y modificar el código siempre que conserve el aviso de autoría y la licencia.
- Los avisos de las dependencias van aparte, en `THIRD-PARTY-NOTICES`, generado con `cargo-about` o `cargo-deny` y `license-checker`. Ahí aparecen los textos MPL-2.0 de los crates de arriba.
- El chequeo del CI debe aceptar MIT, Apache-2.0, BSD-2/3-Clause, ISC, Zlib, Unicode-3.0, Unlicense, 0BSD, BSL-1.0 y MPL-2.0, y fallar con cualquier GPL o AGPL que llegue al instalador.
- Si algún día se modifica uno de los crates MPL-2.0, hay que publicar esos archivos modificados.
