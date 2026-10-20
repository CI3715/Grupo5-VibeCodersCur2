# ADR 0001: Organización del repositorio y workspace de Cargo

- **Estado:** aceptada
- **Fecha:** 2026-10-13

## Contexto

La Guía Técnica (2.1) exige fronteras arquitectónicas visibles y verificables: dominio sin dependencias externas, aplicación que depende solo del dominio, infraestructura que implementa los puertos y una raíz de composición. El repositorio ya tenía `cliente/` (Next.js + Tauri) y `servidor/` (Axum), cada uno con su propio `Cargo.lock`.

## Decisión

Monorepo con un workspace de Cargo en la raíz:

```
crates/dominio/          tipos y reglas del negocio
crates/aplicacion/       casos de uso y puertos (depende de dominio)
crates/infraestructura/  implementaciones reales de los puertos
cliente/src-tauri/       crate app: comandos Tauri y raíz de composición
servidor/                servidor Axum
```

- Cada capa es un crate y las dependencias apuntan hacia adentro: `app → infraestructura → aplicacion → dominio`.
- El crate `app` se queda en `cliente/src-tauri/` porque Tauri lo busca ahí.
- `servidor` es miembro del workspace para poder compartir el futuro crate `contrato` con la app (Guía 1.2), pero no depende de los crates de la app.
- Un solo `Cargo.lock` y un solo `target/` en la raíz.

## Alternativas consideradas

1. **Dos repositorios (app y servidor):** duplica integración continua, versiones y licencia, y compartir `contrato` obliga a publicarlo. Descartada por el tamaño del equipo.
2. **Capas como módulos de un solo crate:** la regla de dependencia quedaría a la disciplina; con crates separados, un crate no puede usar lo que no declara.
3. **Workspace solo de la app, sin el servidor:** más simple, pero compartir `contrato` exigiría rutas entre workspaces y dos `Cargo.lock`.

## Consecuencias

- `cargo build`, `test` y `clippy` con `--workspace` cubren todo con una sola orden.
- Todos los miembros comparten versiones de dependencias (por ejemplo, `hyper` del servidor pasó de 1.11.1 a 1.12.0).
- Tras clonar, la primera compilación con `--workspace` compila la app y el servidor juntos.
- Pendiente: la fitness function de la Guía 2.5 que falle si `dominio` o `aplicacion` declaran `rusqlite`, `tauri` o `reqwest` (con `cargo tree` o `cargo-deny`).
