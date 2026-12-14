# ADR 0001: stack, módulos y límites de tamaño

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: proyecto personal `familiar`, Linux Omarchy/Hyprland, sin objetivo comercial.

## Decisión

- Rust 2024, workspace de Cargo con MSRV 1.88 y dos miembros iniciales:
  - `crates/core`: módulo profundo sin IO (máquina de sesión, policy, approvals, preview).
  - `crates/familiar`: bin + lib con CLI, config, discovery/SSE de Hex y, después, agente/IPC/auditoría.
- UI futura como plugin QML de Quickshell/Omarchy hablando por socket Unix con el daemon Rust. Sin Electron, Tauri ni eframe/egui para el HUD.
- Hotkey vía binding de Hyprland a la CLI; bandeja opcional con `ksni`.
- Audio (`cpal`) y TTS se agregan como crates propios cuando exista la capability y un consumidor real.
- Calidad por máquina: `just check` con límite de 300 líneas por `.rs`, `fmt --check`, `clippy -D warnings`, nextest, `cargo deny check`, `cargo audit`; CI agrega MSRV y `cargo machete`. Funciones limitadas a 80 líneas por `clippy::too_many_lines`.
- `core` no puede depender de `tokio`, `reqwest` ni `std::fs`; el límite se hace cumplir por revisión y machete.

## Alternativas descartadas

- **Electron/Tauri**: un proceso Chromium en segundo plano y un webview para un HUD que ya existe en el shell no se justifican; además roban foco y complican layer-shell en Wayland.
- **eframe/egui**: crea un `xdg_toplevel`; habría que pelear con reglas de Hyprland para fijarlo y que no robe foco.
- **Críticas de claude-opus vía parley (read-only)**: recomendó exactamente dos crates al arranque (core + pilot), HUD en Quickshell, hotkey por binding, primitivas de audio diferidas, y ajustes de lints. Aceptadas. `codex` no respondió: cuota agotada hasta 2027-01-09.
- **Sugerencias de parley no aplicadas**: sacar `cargo audit` del check (se mantiene porque la regla del usuario lo pide; `cargo deny check` ya consulta RustSec) y quitar el job de MSRV (se mantiene porque la regla lo pide; el workspace declara `rust-version`).
- **Límite de líneas**: se eligió 300 por archivo `.rs` (tests incluidos) y 80 por función. El script `scripts/check-lines.sh` está en `just check` y CI; bajar el límite requiere justificar y actualizar este ADR.

## Consecuencias

- `crates/core` se puede testear sin red, sin disco y sin reloj real.
- Cuando `hex`, `agent`, `audio` o `ui` dupliquen responsabilidades o tengan segundo consumidor, se separan en crates propios.
- Los tests de integración usan `#![allow(clippy::unwrap_used, reason = "...")]` porque `clippy.toml` solo aplica a tests dentro de `src`; los tests inline usan la configuración.
