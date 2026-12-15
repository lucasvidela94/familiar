# ADR 0010: slice 6, local Piper TTS with barge-in

- Status: accepted
- Date: 2026-12-14
- Context: TTS was the remaining item in the agreed order (hotkey → HUD → TTS). The default should be local Piper, with cloud TTS optional later.

## Decision

- `crates/familiar/src/tts.rs`: `Speaker` with `TtsConfig`:
  - `enabled` (default `true`), `command` (default `piper`), `model` (no default; empty means silent), `player` (default `pw-play`).
  - Synthesis writes a temporary WAV with `piper --model <model> --output_file <tmp.wav>` fed through stdin, then plays it with the configured player (default `pw-play`).
  - `speak()` is asynchronous and stops the previous speech; `speak_blocking()` is used by tests.
  - `stop()` sets a cancellation flag and kills the current child process; async speaking runs in its own thread so the HUD never blocks.
- HUD engine owns the speaker:
  - stops speech on `ptt_start`, `ptt_stop`, `confirm`, `reject`, `cancel`;
  - speaks the action preview when a confirmation appears;
  - speaks the localized summary after a successful action.
  - Errors from the speech backend are non-fatal to the action flow.
- CLI `familiar run`/`listen` do not speak yet; TTS is currently HUD-only.

## Required local setup

```toml
[tts]
enabled = true
command = "piper"
model = "/path/to/voice.onnx"
player = "pw-play"
```

`piper` and the voice model are not bundled. Any player accepting a WAV path can be used (`pw-play`, `paplay`, `aplay`, `afplay`, ...).

## Verification

- `tts_flow` integration tests use fake piper/player scripts, verify stdin text, model argument, player invocation, and temp WAV cleanup; unconfigured/disabled speakers are no-ops/errors as designed.
- HUD async barge-in is covered by the shared `Speaker::stop` path; process killing is implemented via the tracked child handle.
- `just check-all` must stay green; no new crates were added for TTS.

## Pending

- Tray icon: deliberately deferred because `tray-icon` on Linux needs a GTK main loop alongside eframe; it gets its own slice.
- Cloud TTS, voice selection UI and per-language voice mapping.
