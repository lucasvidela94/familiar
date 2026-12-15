# Reglas de familiar

## Antes de tocar código

Escribí tres líneas: **Y** (problema real), **Supuesto** (premisa más frágil) y **Falsificador** (comando, test o cita que lo tira). Si el supuesto no se puede verificar contra el entorno, es pregunta para el usuario.

## Comandos

- `just check` corre `scripts/check-lines.sh`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo nextest`, `cargo deny check` y `cargo audit`.
- `just check-all` agrega `cargo machete`.
- Antes de dar algo por terminado: correr `just check` y pegar la salida.
- Si falta una herramienta local (hoy `cargo-nextest`, `cargo-deny`, `cargo-audit`, `cargo-machete`, `just`), correr los comandos equivalentes de Cargo y decir cuál faltó; no fingir que `just check` pasó.

## Límites de tamaño

- **Máximo 300 líneas por archivo `.rs`**, tests incluidos. Lo verifica `scripts/check-lines.sh`, que corre dentro de `just check` y en CI.
- **Máximo 80 líneas por función**, verificado por `clippy::too_many_lines` con `too-many-lines-threshold = 80` en `clippy.toml`.
- Si un archivo se acerca al límite, partir por módulo o por tipo antes de seguir; no meter lógica en `main.rs`.
- No tocar el límite con `#[allow]`; si hace falta subirlo, va en un ADR con razón.
- Señal de god object: struct con demasiados campos, módulo con muchas responsabilidades o archivo que concentra varios estados de la máquina. Partir por seam, no por archivo al azar.

## Reglas de tooling adoptadas de Hex

- `clippy.toml` permite `unwrap`/`expect`/`panic`/`dbg` solo en tests y prohíbe `std::env::var` y `std::time::SystemTime::now` (usar `var_os`/config y `now_ms` como dato).
- Lints de workspace en `deny`: `unsafe_op_in_unsafe_fn`, `await_holding_lock`, `await_holding_refcell_ref`, `disallowed_methods`, `disallowed_types`, además de los propios.
- Tests con nextest usando `.config/nextest.toml`: timeout lento 15s (kill tras 2), `fail-fast = false`, perfil `ci` con timeout 60s y retries. Correr con `--locked --no-tests=warn`.
- CI: acciones fijadas por SHA, `persist-credentials: false`, `concurrency` con cancelación, `timeout-minutes`, `--locked`, perfil `ci`.
- Privacidad de logs (de Hex): nunca persistir texto dictado, audio, URLs completas, títulos de ventana ni payloads; el audit guarda solo acción/id/decisión. Audio y frames de pantalla son efímeros y los archivos de estado son owner-only.
- No shell-out a `curl` para HTTPS: un solo módulo cliente; los child processes se construyen por un helper cuando exista ejecutor.

## i18n

- Every user-facing string (CLI, HUD, previews, narratives, summaries) goes through `familiar-i18n` keys: `Key` in `crates/i18n/src/keys.rs`, exhaustive dictionaries in `en.rs` and `es.rs`, interpolation with `trf`.
- Never add a literal user-facing string in Rust; add the key in both dictionaries and use `tr`/`trf`.
- Default language is English; `language` config or `FAMILIAR_LANG`/`LANG` selects Spanish.

## Código

- Errores: `thiserror` en libs, `anyhow` solo en binarios. Nada de `Box<dyn Error>` ni `String` como error.
- No agregar dependencias sin justificarlo en el PR/ADR y sin pasar `cargo machete`.
- No usar `.clone()` para callar al borrow checker. Si hace falta, explicar por qué.
- No crear traits ni wrappers con una sola implementación. Un seam real aparece cuando hay dos adapters o dos consumidores.
- Sin comentarios que repitan el código. Un porqué que el código no puede decir se justifica y se pide antes; los comentarios preexistentes quedan.
- `unsafe_code = "forbid"`. `unwrap`, `expect`, `panic`, `todo`, `dbg_macro` y `clone_on_ref_ptr` están denegados. En tests se permite `unwrap`/`expect`/`panic` (configurado en `clippy.toml` o `#![allow(..., reason = "...")]` en tests de integración).
- Si un lint molesta, se permite con `#[allow(..., reason = "...")]` local; no se apaga en el workspace.
- Doc comments solo si agregan contrato o invariante; no repiten el nombre de la función.

## Arquitectura (codebase-design)

- **`crates/core`** es el módulo profundo: máquina de estados de sesión, política de riesgo determinística, tokens de aprobación y preview. Sin IO: no `tokio`, `reqwest`, `std::fs` ni relojes del sistema.
- **`crates/familiar`** es el adaptador de entrada: CLI, config, discovery/API de Hex, y más adelante agente, IPC y auditoría. Se agrega un crate nuevo solo cuando es una herramienta con responsabilidad propia o hay un segundo consumidor real.
- El borde principal es **core puro vs. el resto**. Toda consecuencia de una decisión sale como `Effect`; todo lo que entra es un `Event`.
- `Event::BargeIn`/`Cancel` cancela el turno; cualquier evento tardío con el mismo `TurnId` no produce efectos.
- El tiempo entra como dato (`now_ms`), nunca vía un trait `Clock`.
- `RiskPolicy::tier(&Action)` es una función determinística de la acción tipada; ningún campo que venga del LLM decide el riesgo.
- `ActionId` es SHA-256 de la `Action` tipada serializada de forma canónica. No usar `DefaultHasher` ni hash del JSON crudo del LLM.
- Las aprobaciones son de un solo uso, expiran y se atan a `(turn, action_id, expires_at_ms)`. Un snapshot no conserva aprobaciones pendientes.
- Tests de parsers con `proptest`; tests de salidas/copy con `insta`; invariantes de la máquina con secuencias de eventos en `proptest`.
- `main.rs` solo parsea argumentos, llama a la lib e imprime; la lógica vive en módulos testeables.

## Señales de slop a revisar

- `main.rs` gigante o lógica de negocio fuera de `crates/core`/módulos.
- Tests sin assertions o que solo comprueban que no hace panic.
- Generics, traits o wrappers premature.
- `unwrap`/`expect`/`panic` fuera de tests.
- Archivos o funciones pasando los límites sin ADR.
- Dependencias nuevas sin uso o sin justificación.
