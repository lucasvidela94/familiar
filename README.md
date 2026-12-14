# familiar

Compañero de voz personal, local-first, para Linux/Hyprland (Omarchy). Reutiliza el STT local de [Hex](https://github.com/anomalyco/hex) vía su API local `/streams`, pide un plan a un modelo barato OpenAI-compatible y ejecuta acciones con confirmación explícita y preview.

Es personal y no comercial. No hay backend propio ni telemetría.

## Estado

Scaffold inicial más el núcleo puro y los primeros adapters:

- `crates/core`: máquina de estados de sesión, política de riesgo determinística, aprobaciones ligadas a hash y previews. Sin IO.
- `crates/familiar`: CLI (`doctor`, `config`, `preview`, `run`, `transcribe`), configuración TOML, discovery de Hex (`local-api.json`), cliente real de Hex `/streams` (create/audio/events/finish) con entrada WAV, decoder SSE tipado y cliente del agente OpenAI-compatible con preview/confirmación en terminal (dry-run).
- `audio` + `listen`: captura de micrófono con `cpal`, resampling a 16 kHz, SSE incremental mientras se envía audio y comando `familiar listen [--seconds N] [--no-agent]`.
- Pendiente (siguientes slices): hotkey global/push-to-talk, ejecutor de acciones con allowlist, HUD en Quickshell y TTS.

## Stack

- Rust 2024, workspace de Cargo, MSRV 1.88 (lo exige el árbol de dependencias).
- Núcleo sin dependencias de IO; adapters en `crates/familiar`.
- Para la UI: plugin QML del shell de Omarchy/Quickshell (overlay `WlrLayer.Overlay`, sin robar foco) hablando por socket Unix; bandeja opcional con `ksni`; hotkey vía binding de Hyprland a la CLI. Sin Electron ni Tauri.
- Audio más adelante con `cpal` solo si Hex `/streams` exige que el cliente mande los chunks.
- TTS diferido; la salida por defecto es texto en el HUD.
- `just check` corre `cargo deny check` y `cargo audit` por regla del proyecto; `deny` ya consulta RustSec, ver `docs/adr/0001-stack-and-modules.md`.

## Uso

```sh
cargo run -p familiar -- doctor
cargo run -p familiar -- config
cargo run -p familiar -- preview '{"kind":"open_app","app":"Firefox"}'
cargo run -p familiar -- run "abrí Firefox"
cargo run -p familiar -- transcribe /tmp/audio.wav
cargo run -p familiar -- run --wav /tmp/audio.wav
cargo run -p familiar -- listen --seconds 3 --no-agent
```

`run` necesita una API key en la variable de entorno configurada (`DEEPSEEK_API_KEY` por defecto) y un endpoint OpenAI-compatible en `~/.config/familiar/config.toml`. Muestra preview y confirmación `[s]/[n]/[c]`; por ahora la ejecución es dry-run. `transcribe` y `run --wav` usan Hex local mediante `/streams`; el WAV debe ser mono a 16 kHz PCM 16/float 32 (por ejemplo `ffmpeg -i entrada -ar 16000 -ac 1 -c:a pcm_s16le salida.wav`).

`preview` también puede recibir un JSON de `Action` y muestra preview, tier de riesgo e id canónico.

## Verificación

```sh
just check
just check-all
```

`just check` incluye el límite de 300 líneas por archivo `.rs` (`scripts/check-lines.sh`), formato, clippy con warnings como errores, tests, `cargo deny check` y `cargo audit`. `clippy.toml` además limita funciones a 80 líneas y adopta las reglas de linter de Hex (tests, `disallowed-methods`, timeout de nextest en `.config/nextest.toml`, CI con acciones pinneadas por SHA). Ver `docs/adr/0003-hex-tooling.md`.

## Estructura

```text
crates/core/    máquina de estados, policy, approvals, preview
crates/familiar/   CLI, config, adapter Hex (discovery + SSE)
docs/           arquitectura, UX y ADRs
scripts/        check-lines.sh
```

Leer `AGENTS.md` antes de modificar código y `docs/architecture.md` para el mapa de módulos e invariantes.
