# ADR 0008: HUD multiplataforma (sin Quickshell/Omarchy)

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: el ADR 0001 había propuesto un plugin QML de Quickshell/Omarchy. Eso acopla la UI a Linux + Omarchy y contradice el objetivo global (Windows, macOS y Linux). La propuesta venía de la crítica de parley, que optimizó para esta máquina y no para portabilidad.

## Decisión

- La UI/HUD será una app Rust nativa multiplataforma con **`eframe`/`egui`** (misma base Rust, sin Electron, sin Tauri/webview y sin QML del shell).
- El HUD será un módulo/adaptador delgado: muestra `State`/`Effect`s y emite `Event`s (`Arm`, `BeginListening`, `TranscriptFinal`, `Confirm`, `Reject`, `Cancel`, `BargeIn`). Toda la lógica sigue en `familiar-core`.
- **Tray**: `tray-icon` (Windows/macOS/Linux) detrás de un adapter chico; opcional, el HUD también puede vivir sin bandeja.
- **Hotkeys / push-to-talk**: seam de plataforma con adapters reales:
  - Windows: `RegisterHotKey`/hook de teclado para hold-release o toggle;
  - macOS: Carbon/`CGEventTap` según permisos;
  - Linux X11: `global-hotkey`/XRecord;
  - Linux Wayland: `xdg-desktop-portal` GlobalShortcuts para toggle y, como fallback en compositores sin portal completo (p. ej. Hyprland), binding del compositor llamando a la CLI por IPC. No se mete código específico de Hyprland en el core ni en el HUD.
- **IPC CLI↔proceso**: transporte abstracto; Unix socket en macOS/Linux y named pipe en Windows (o loopback con token owner-only). La UI y el motor pueden vivir en el mismo proceso; la CLI solo se usa para bindings externos/headless.
- En Wayland el posicionamiento de una ventana `xdg_toplevel` lo decide el compositor; para overlay perfecto en Linux Wayland se podrá sumar un adapter `layer-shell` opcional por compositor, sin cambiar el HUD ni el protocolo.
- El ejecutor `crates/desktop` también se parte por plataforma: `linux` (Hyprland) hoy, `macos` (ScreenCaptureKit/AX/CGEvent) y `windows` (UIA/SendInput) después, detrás de la misma interfaz `Desktop`.

## Consecuencias

- Desaparece la dependencia de Quickshell/Omarchy en el plan; Omarchy solo queda como entorno de desarrollo y adapter Linux actual.
- `eframe`/`egui`, `tray-icon` y hotkeys se agregan como crates nuevos (`crates/hud` y, si hace falta, `crates/hotkeys`) cuando se implemente el slice.
- `cargo deny`/MSRV deberán revisarse al sumar esas dependencias; si alguna no cumple licencia o MSRV 1.88, se busca alternativa.
- El ADR 0001 queda parcialmente superseded en su sección de UI por este ADR.
