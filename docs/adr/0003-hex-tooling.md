# ADR 0003: reglas de tooling y linter adoptadas de Hex

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: revisión de `anomalyco/hex` (`AGENTS.md`, `Cargo.toml`, `clippy.toml`, `.config/nextest.toml`, `scripts/check`, `.github/workflows/compile.yml`).

## Adoptado

- `clippy.toml`: permitir `unwrap`/`expect`/`panic`/`dbg` en tests; prohibir `std::env::var` (usar `var_os`/config) y `std::time::SystemTime::now` (el tiempo entra como `now_ms` o reloj inyectado).
- `[workspace.lints.rust]`: `unsafe_op_in_unsafe_fn = "deny"` además de `unsafe_code = "forbid"` y `unused_must_use = "deny"`.
- `[workspace.lints.clippy]`: `await_holding_lock`, `await_holding_refcell_ref`, `disallowed_methods` y `disallowed_types` en `deny`, además de los lints estrictos propios (`unwrap_used`, `expect_used`, `panic`, `todo`, `dbg_macro`, `clone_on_ref_ptr`).
- `.config/nextest.toml`: timeout lento 15s con kill tras 2 períodos, `fail-fast = false`, salida de fallos al final, perfil `ci` con timeout 60s y retries.
- CI: acciones fijadas por SHA, `persist-credentials: false`, `concurrency` que cancela runs viejos, `timeout-minutes`, comandos con `--locked`, perfil `ci` de nextest.
- `AGENTS.md`: reglas de privacidad de logs (nunca texto dictado, audio, URLs completas, títulos de ventana ni payloads; el audit guarda solo resumen/id/decisión) y disciplina de límites de archivo con excepciones que solo bajan.

## No adoptado (o adaptado)

- Hex usa 800 líneas no-test (aviso) / 1500 (fallo) y excepciones que solo bajan; acá el límite es más estricto: **300 líneas totales por `.rs`** y **80 por función**, sin excepciones. Si alguna vez hace falta, se justifica en un ADR y se actualiza el script.
- Hex permite `unwrap_used`/`expect_used` y `todo` en warn por deuda histórica; acá arrancan prohibidos.
- Hex tiene `scripts/check` con códigos de salida por etapa; acá `just check` cumple ese rol y suma `cargo deny check` y `cargo audit` por regla del proyecto.
- Las reglas de Wayland de Hex (un solo camino por portales, sin código específico de compositor) no se adoptan todavía: el HUD apunta a Omarchy/Quickshell; si se generaliza, se revisa en otro ADR.

## Consecuencias

- Las reglas de Hex que atrapan slop por máquina quedan activas sin relajar las nuestras.
- Las acciones de CI quedan reproducibles y con permisos mínimos.
