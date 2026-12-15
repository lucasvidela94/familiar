<p align="center">
  <img src="assets/logo/familiar-avatar.png" width="128" alt="familiar">
</p>

# familiar

<a href="https://opencode.ai"><picture><source media="(prefers-color-scheme: dark)" srcset="https://opencode.ai/brand/badges/opencode-built-with-g-dark-20.svg"><img alt="Built with OpenCode" src="https://opencode.ai/brand/badges/opencode-built-with-g-light-20.svg" height="20" /></picture></a>

familiar is a local-first voice companion for your desktop. Hex listens and
transcribes on-device; familiar asks a model for one action, shows what it is
about to do, and only acts with your approval.

## How it works

- you speak or type, and Hex transcribes locally through its `/streams` API
- familiar sends the text to any OpenAI-compatible model configured in your TOML
- the model proposes one typed `Action`; `familiar-core` assigns its risk tier
- read-only actions run and are logged; reversible and high-impact actions show
  a preview and wait for an explicit confirmation
- duplicate approvals are impossible: each one is bound to the action hash,
  single-use, and expires; a restart drops pending approvals
- audio and screen frames are ephemeral; logs never store dictated text, URLs,
  window titles, or raw payloads

## What it does

- `familiar run "abrí Firefox"`: asks the model for an action, previews it, and
  asks `[s] confirmar / [n] rechazar / [c] cancelar`; with `desktop.dry_run = false`
  the confirmed action runs through the Hyprland/Linux executor (still dry-run by
  default)
- `familiar transcribe audio.wav`: transcribes a 16 kHz mono WAV through the
  running Hex app using `/streams` create, audio chunks, SSE events, and finish
- `familiar run --wav audio.wav`: transcribes with Hex and continues into the
  same preview/confirmation flow
- `familiar listen`: captures the microphone, resamples to 16 kHz, streams audio
  chunks to Hex, prints live partials and segments, and stops on Ctrl+C or
  `--seconds N` (`--no-agent` prints the transcript only)
- `familiar hud`: cross-platform HUD (eframe/egui) with Talk/Stop/Confirm/Reject/Cancel,
  live partials, the action preview, and optional local Piper TTS with barge-in;
  runs a portable loopback IPC server
- `familiar ptt start|stop|toggle`, `familiar confirm|reject|cancel`, `familiar status`:
  control a running HUD over IPC (useful for Wayland compositor bindings)
- `familiar doctor`, `familiar config`, `familiar preview '<action-json>'`:
  inspect the environment, config, and action previews/risk tiers
- **i18n**: English default with a Spanish dictionary in `familiar-i18n`; select with
  `language = "es"` or `FAMILIAR_LANG=es`
- a deterministic policy engine in `crates/core`, tested with `proptest` over
  random event sequences and snapshots for previews and tool schema
- `familiar-desktop` executor: `observe`, `open_app`, `focus_window`, `type_text`,
  `key_press`, `click`, `delete_file` (moves to Trash), and `run_command` only for
  programs in `desktop.allowed_commands`; tokens are re-verified and single-use

## Status

| Slice | State |
| --- | --- |
| Core state machine, risk tiers, approvals, previews | done |
| OpenAI-compatible agent + terminal confirmation (dry-run) | done |
| Hex `/streams` client + WAV transcription | done |
| Live microphone capture, incremental SSE, `listen` | done |
| Desktop executor with allowlist and token re-verification | done (opt-in with `dry_run = false`) |
| Cross-platform HUD (eframe/egui), IPC, global hotkey on Win/macOS/X11 | done |
| Local Piper TTS with barge-in in the HUD | done (configure a voice) |
| Wayland IPC bindings, tray icon, screenshots/OCR | next |

## Requirements

- Linux with PipeWire or ALSA (developed on Omarchy/Hyprland)
- [Hex](https://github.com/anomalyco/hex) running with a GGUF model loaded
- Rust 1.88 or newer to build from source
- An OpenAI-compatible endpoint and its API key in the configured environment
  variable (`DEEPSEEK_API_KEY` by default)
- WAV input must be mono, 16 kHz, PCM16 or float32:

```sh
ffmpeg -i entrada -ar 16000 -ac 1 -c:a pcm_s16le salida.wav
```

## Install

Build from source and install the binary in your own `~/.local/bin`:

```sh
git clone https://github.com/lucasvidela94/familiar.git
cd familiar
cargo build --release -p familiar
install -Dm755 target/release/familiar ~/.local/bin/familiar
```

## Configuration

Configuration lives in `~/.config/familiar/config.toml`. Every field has a
default, so the file is optional:

```toml
language = "en"

[hex]
data_dir = "/home/tu-usuario/.local/share/hex"

[agent]
base_url = "https://api.deepseek.com"
model = "deepseek-chat"
api_key_env = "DEEPSEEK_API_KEY"

[approvals]
ttl_ms = 30000

[desktop]
dry_run = true
allowed_commands = []

[tts]
enabled = true
command = "piper"
model = "/path/to/voice.onnx"
player = "pw-play"
```

`hex.data_dir` is the folder that contains Hex's `local-api.json`; omit it to
use `$XDG_DATA_HOME/hex` or `~/.local/share/hex`. `agent.base_url` can point to
any OpenAI-compatible provider and `agent.model` is passed through as-is.
`language` is optional (`en` or `es`; defaults to `en`, or `FAMILIAR_LANG`/`LANG`
if set). `desktop.dry_run` defaults to `true`; set it to `false` to execute
confirmed actions. `desktop.allowed_commands` is the allowlist for `run_command`
(`program` is matched exactly; empty means no shell commands). For TTS, point
`tts.model` at a local Piper voice; without a model the speaker is silent.

Check what familiar resolved:

```sh
familiar doctor
familiar config
```

## Command line

```sh
familiar doctor
familiar config
familiar preview '{"kind":"open_app","app":"Firefox"}'
familiar run "abrí Firefox"
familiar transcribe /tmp/audio.wav
familiar run --wav /tmp/audio.wav
familiar listen --seconds 5 --no-agent
familiar listen
familiar hud
familiar ptt start
familiar ptt stop
familiar confirm
familiar status
```

`run` and `listen` need the agent API key; `transcribe` and `listen --no-agent`
only need the running Hex app. On Wayland the HUD skips native global hotkeys;
bind `familiar ptt start` / `familiar ptt stop` in your compositor instead (on
Windows, macOS and X11 the HUD registers `Ctrl+Alt+Space` as push-to-talk).

## Architecture

```text
crates/core     Pure session: states, events, effects, risk and approvals (no IO)
crates/i18n     Typed en/es dictionaries (familiar-i18n), default English
crates/desktop  Linux/Hyprland executor: gtk-launch, hyprctl, wtype, gio trash, ydotool
crates/familiar CLI, config, Hex /streams + SSE + WAV, agent, audio, IPC and HUD
```

`core` is a deep module with no network, filesystem, or clock access: time
enters as `now_ms` data and every side effect leaves as an `Effect`. The Hex
client speaks to the local API with the discovery token and per-stream owner
token; the agent client only proposes typed actions. Input and action planning
are isolated from risk evaluation, so an untrusted model output can never pick
its own risk tier.

More docs are in [`docs/`](docs/):

- [`docs/architecture.md`](docs/architecture.md): module map, invariants, seams
- [`docs/ux-spec.md`](docs/ux-spec.md): HUD states, confirmation copy, metrics
- [`docs/adr/`](docs/adr/): stack, naming, tooling, and slice decisions

## Development

```sh
just check-all
```

`just check` runs the 300-line-per-file guard, `cargo fmt --check`, clippy with
warnings as errors (functions are capped at 80 lines), nextest, `cargo deny
check`, and `cargo audit`. `just check-all` adds `cargo machete`. CI also checks
the Rust 1.88 MSRV, pins actions by SHA, and runs tests with nextest timeouts.

## Known limits

- `desktop.dry_run` defaults to `true`; real execution is opt-in
- `send_message` has no adapter yet; `click` needs `ydotool` (not installed here)
- push-to-talk is currently a foreground `familiar listen`; the global hotkey
  and cross-platform HUD are next
- screen observation uses `hyprctl` active-window metadata; screenshot capture
  and OCR/vision are not wired yet
- tray icon integration is still pending (TTS is HUD-only for now)
- low-level error diagnostics are still English; UI/CLI copy is dictionary-based
- no action replay yet: `SessionMachine::snapshot` drops pending approvals

## Contributing

This is a personal project. If you find a bug or have an idea, open an issue
with the command you ran and what you expected.

MIT licensed.
