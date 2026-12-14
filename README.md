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
  asks `[s] confirmar / [n] rechazar / [c] cancelar`; execution is dry-run for now
- `familiar transcribe audio.wav`: transcribes a 16 kHz mono WAV through the
  running Hex app using `/streams` create, audio chunks, SSE events, and finish
- `familiar run --wav audio.wav`: transcribes with Hex and continues into the
  same preview/confirmation flow
- `familiar listen`: captures the microphone, resamples to 16 kHz, streams audio
  chunks to Hex, prints live partials and segments, and stops on Ctrl+C or
  `--seconds N` (`--no-agent` prints the transcript only)
- `familiar doctor`, `familiar config`, `familiar preview '<action-json>'`:
  inspect the environment, config, and action previews/risk tiers
- a deterministic policy engine in `crates/core`, tested with `proptest` over
  random event sequences and snapshots for previews and tool schema

## Status

| Slice | State |
| --- | --- |
| Core state machine, risk tiers, approvals, previews | done |
| OpenAI-compatible agent + terminal confirmation (dry-run) | done |
| Hex `/streams` client + WAV transcription | done |
| Live microphone capture, incremental SSE, `listen` | done |
| Global hotkey / push-to-talk, action executor with allowlist, HUD in Quickshell, TTS | next |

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
[hex]
data_dir = "/home/tu-usuario/.local/share/hex"

[agent]
base_url = "https://api.deepseek.com"
model = "deepseek-chat"
api_key_env = "DEEPSEEK_API_KEY"

[approvals]
ttl_ms = 30000
```

`hex.data_dir` is the folder that contains Hex's `local-api.json`; omit it to
use `$XDG_DATA_HOME/hex` or `~/.local/share/hex`. `agent.base_url` can point to
any OpenAI-compatible provider and `agent.model` is passed through as-is.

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
```

`run` and `listen` need the agent API key; `transcribe` and `listen --no-agent`
only need the running Hex app.

## Architecture

```text
crates/core     Sesión pura: estados, eventos, efectos, riesgo y aprobaciones (sin IO)
crates/familiar CLI, config, cliente de Hex (/streams + SSE + WAV), agente y audio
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

- `Execute` is still a dry-run; the desktop executor and allowlist come next
- push-to-talk is currently a foreground `familiar listen`; the global hotkey
  and Quickshell HUD are next
- Wayland input/capture on Hyprland will use `hyprctl`, `grim`/portal, `wtype`,
  and ydotool-style virtual input once the executor exists
- no action replay yet: `SessionMachine::snapshot` drops pending approvals

## Contributing

This is a personal project. If you find a bug or have an idea, open an issue
with the command you ran and what you expected.

MIT licensed.
