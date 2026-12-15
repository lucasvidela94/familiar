# ADR 0009: slice 5, HUD, global hotkey/IPC and i18n

- Status: accepted
- Date: 2026-12-14
- Context: next in order were global hotkey/push-to-talk, a cross-platform HUD and i18n; the user rejected Quickshell/Omarchy coupling and asked for English or a dictionary-based i18n design.

## Decision

- HUD in `crates/familiar/src/hud/` using `eframe` 0.33 (MSRV 1.88) + `egui` with a frameless, always-on-top, transparent window; the HUD only renders `HudView` and sends IPC commands (`Talk`, `Stop`, `Confirm`, `Reject`, `Cancel`).
- Engine in `hud/engine/` owns the core state machine, live audio worker, agent call and desktop executor on a dedicated thread; the UI polls a shared `HudView` snapshot.
- Portable IPC in `src/ipc.rs`: loopback TCP on `127.0.0.1`, discovery file with port + random token under the runtime dir, JSON-lines requests (`ptt_start`, `ptt_stop`, `ptt_toggle`, `confirm`, `reject`, `cancel`, `status`). Works on Unix and Windows without named-pipe/Unix-socket cfgs; CLI commands (`familiar ptt`, `confirm`, `reject`, `cancel`, `status`) talk to a running HUD.
- Global hotkeys: `global-hotkey` 0.11 (Windows/macOS/X11) registers `Ctrl+Alt+Space` with press/release for push-to-talk. On Wayland the HUD skips native registration and external IPC binds (`familiar ptt start` / `ptt stop`) work with compositor bindings. Tray integration is still pending.
- i18n: new crate `crates/i18n` (`familiar-i18n`) with `Lang { En, Es }`, typed `Key`, exhaustive dictionaries `en.rs`/`es.rs`, and `trf` named-placeholder interpolation. Default is English; select via `language = "es"` in config or `FAMILIAR_LANG`/`LC_ALL`/`LANG`. All preview, CLI, session, HUD, listen and desktop summary strings go through keys. Low-level error diagnostics remain English for now.

## Consequences

- Added dependencies: `eframe`/`egui` (glow, wayland, x11), `global-hotkey`, `getrandom`. `deny.toml` allows `BSL-1.0`, `OFL-1.1`, `Ubuntu-font-1.0` pulled by egui's default fonts/clipboard. `cargo audit` reports one allowed unmaintained warning for `ttf-parser` (transitive from egui).
- `crates/desktop` was split into `lib.rs`, `types.rs`, `actions.rs` to keep files under 300 lines.
- Tests now include IPC roundtrip/auth, i18n lookup/interpolation and English/Spanish preview snapshots; 53 tests pass.
- Next: tray icon, additional platform adapters, screenshots/OCR, TTS, audit JSONL and translating error diagnostics if needed.
