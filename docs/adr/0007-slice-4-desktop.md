# ADR 0007: slice 4, ejecutor de escritorio con allowlist

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: el módulo `desktop` es el que faltaba para ejecutar `Action` sobre la PC; `core` decide, `familiar` orquesta y ahora `familiar-desktop` actúa.

## Decisión

- Crate nuevo `crates/desktop` (`familiar-desktop`) detrás de la interfaz profunda:
  `Desktop::execute(turn, &Action, &Authorization, now_ms) -> Result<Outcome, DesktopError>`.
- Verificación defensiva en el executor: recalcula `ActionId::of(action)`, exige `Authorization::Policy` solo para `ReadOnly`, valida `action_id`, `turn`, ventana `issued_at_ms <= now_ms <= expires_at_ms` y consume el token una sola vez en un `HashSet` interno.
- `DesktopConfig` en TOML:
  - `dry_run = true` por defecto (comportamiento seguro; hay que poner `false` para ejecutar de verdad);
  - `allowed_commands = []` para `RunCommand`; un programa fuera de la allowlist se deniega sin ejecutar.
- Adapter Linux/Hyprland:
  - `Observe`: `hyprctl -j activewindow` (o filtra por app si se pide);
  - `OpenApp`: resuelve el `.desktop` por nombre/clase en `XDG_DATA_HOME`/`XDG_DATA_DIRS` y lanza `gtk-launch <id>.desktop` sin shell; si no existe, `AppNotFound`;
  - `FocusWindow`: `hyprctl dispatch focuswindow title:...`;
  - `TypeText`: `wtype -- <texto>`;
  - `KeyPress`: parser de combos (`Control+S` → `-M ctrl -k s -m ctrl`) a `wtype`;
  - `Click`: `hyprctl dispatch movecursor x y` + `ydotool click 0xC0` (requiere ydotool instalado; si falta, error de comando);
  - `DeleteFile`: `gio trash -- <path>` (a la papelera, nunca `rm`);
  - `RunCommand`: `Command::new(program).args(args)` directo, sin shell, solo si está allowlisted;
  - `SendMessage`: devuelve `Unsupported` por ahora.
- `runner.rs` es un seam privado con dos adapters reales: `ProcessRunner` y `FakeRunner` en tests (justificado por codebase-design). Los tests cubren autorización, tokens reusados/vencidos, allowlist, resolución de `.desktop` y comandos generados.
- La sesión crea `Desktop::new(config.desktop)` y reemplaza el dry-run fijo por `desktop.execute`; `Outcome::DryRun` conserva la salida `dry-run [quien]: ...` y `Outcome::Completed` imprime `ok: ...`.

## Consecuencias

- Con la config default nada se ejecuta: `dry_run = true`. Para probar en tu escritorio hay que poner `dry_run = false`; las acciones reversibles y de alto impacto siguen pidiendo confirmación en la terminal.
- Faltan: hotkey global/push-to-talk, HUD Quickshell, TTS, `SendMessage`, y auditar en JSONL cada ejecución.
- `ydotool` no está instalado en esta máquina; el resto de las herramientas (`hyprctl`, `wtype`, `gtk-launch`, `gio`) sí.
