# Arquitectura

## Objetivo

Un compañero de voz para el escritorio personal: el usuario habla o escribe, Hex transcribe localmente, un agente barato propone una acción, el sistema muestra un preview y solo ejecuta lo aprobado. Todo corre en la máquina del usuario; el audio crudo y los frames de pantalla no se persisten.

## Lenguaje de diseño

Usamos el vocabulario de codebase-design:

- **Módulo**: cualquier cosa con interfaz e implementación.
- **Interfaz**: todo lo que un llamador necesita saber (tipos, invariantes, orden, errores, performance).
- **Seam**: lugar donde vive una interfaz y se puede cambiar el comportamiento sin editarlo.
- **Adapter**: implementación concreta que satisface una interfaz en un seam.
- **Deep module**: mucha conducta detrás de una interfaz chica.
- **Leverage / Locality**: lo que ganan llamadores y mantenedores.

## Mapa de módulos

```text
crates/core                 módulo profundo, puro, sin IO
  action.rs                 Action, ActionId (SHA-256 canónico), TurnId
  policy.rs                 RiskTier, tier(&Action), ApprovalToken, Authorization
  preview.rs                copy determinístico del preview
  machine/                  SessionMachine: State, Event, Effect
    types.rs                tipos serializables
    apply.rs                transiciones de plan/confirmación/rechazo
    control.rs              cancel/pause/resume/action/tick

crates/desktop                 ejecutor de acciones Linux/Hyprland (side effects)
  runner.rs                 seam privado: ProcessRunner + FakeRunner (tests)
  commands.rs               resolución .desktop, keysyms wtype, dirs XDG

crates/familiar                adapters y entrada
  cli.rs                    clap + comandos doctor/config/preview
  config.rs                 TOML, defaults, parse estricto
  error.rs                  errores de la lib (thiserror)
  hex/discovery.rs          lectura de local-api.json, token redactado
  hex/sse.rs                decoder SSE incremental -> StreamEvent
  hex/client.rs             cliente HTTP/SSE de /streams (create/audio/events/finish)
  hex/wav.rs                lectura WAV (hound) y encoding f32le
  agent/schema.rs           SYSTEM_PROMPT + JSON Schema de Action
  agent/client.rs           cliente ureq OpenAI-compatible (tool propose_action)
  session.rs                lazo texto -> agente -> Event -> preview/confirmación
  listen.rs                 audio en vivo -> Hex /streams -> eventos -> agente
  audio/capture.rs          captura cpal (f32/i16/u16 -> mono)
  audio/resample.rs         resampler lineal a 16 kHz
  clock.rs                  borde único de reloj del binario (now_ms)

Docs: docs/architecture.md, docs/ux-spec.md, docs/adr/
```

### Por qué dos crates

`core` es el único borde que importa hoy: estado y decisión sin IO. `pilot` agrupa adapters con un solo consumidor; `hex`, `agent`, `audio` y `ui` se separan recién cuando tengan segundo consumidor o cuando sus tests lo justifiquen. Ver ADR 0001.

## Interfaz de `core`

### `ActionId`

`ActionId::of(&Action) -> Result<ActionId, ActionError>` serializa la acción tipada con `serde_json` (structs ordenados, sin mapas) y aplica SHA-256. El id no depende de campos del LLM ni del orden de un `HashMap`. `Display` es hex.

### `RiskTier`

`tier(&Action) -> RiskTier` es una función pura y exhaustiva:

| Tier | Acciones | Autorización |
| --- | --- | --- |
| `ReadOnly` | `Observe` | `Authorization::Policy`, se loguea |
| `Reversible` | `OpenApp`, `FocusWindow`, `TypeText`, `Click`, `KeyPress` | aprobación del usuario, un solo uso |
| `HighImpact` | `SendMessage`, `DeleteFile`, `RunCommand` | aprobación del usuario, un solo uso, copy con consecuencia |

### `SessionMachine`

`SessionMachine::apply(Event) -> Vec<Effect>` es la interfaz principal. Es pura salvo por mutar su propio estado y sus invariantes son:

1. **Época por turno**: todo `Effect` lleva `TurnId`; eventos de un turno cancelado no producen efectos.
2. **Tiempo como dato**: `PlanReady`, `Confirm`, `Resume` y `Tick` traen `now_ms`. No hay trait `Clock`.
3. **Aprobación ligada a la acción**: `Effect::Execute` con `Authorization::User(token)` requiere `token.action_id == ActionId::of(&action)`, mismo `turn`, `issued_at_ms <= expires_at_ms`, y un `RequestConfirmation` previo con `(turn, action_id, expires_at_ms)`.
4. **Un solo uso**: cada token aparece una sola vez en la traza; confirmar dos veces no ejecuta dos veces.
5. **Expiración**: si `now_ms > expires_at_ms` no se ejecuta; se emite `ConfirmationExpired`.
6. **Pausa**: `Pause` conserva la acción pendiente y su vencimiento; `Resume` restaura el estado o expira si ya venció.
7. **Reinicio seguro**: `snapshot()` no conserva aprobaciones pendientes; `restore()` arranca en `Idle` si había una confirmación en curso.
8. **Barge-in**: `Cancel`/`BargeIn` emiten `CancelWork { turn }` y devuelven a `Idle`; los adapters deben cancelar LLM/TTS/tools en vuelo y descartar eventos viejos.

Estas propiedades se testean con `proptest` en `crates/core/tests/invariants.rs` y casos concretos en `machine_confirm.rs` y `machine_lifecycle.rs`.

## Flujo end-to-end planeado

```text
micrófono / texto
   │
   ▼
Hex local API: POST /streams + chunks 16 kHz mono + SSE
   │  partial / segment / final
   ▼
pilot: TurnId + TranscriptFinal
   │  Effect::RequestPlan
   ▼
agente OpenAI-compatible (DeepSeek Flash 1214 u otro configurado)
   │  Action tipada
   ▼
core: PlanReady -> tier -> RequestConfirmation (si aplica)
   │  Confirm / Reject / BargeIn / Pause
   ▼
ejecutor de acciones (adapter por plataforma) + preview en HUD
   │
   ▼
audit log JSONL + HUD / TTS opcional
```

### Integración Hex

- `Discovery::load_default()` lee `$XDG_DATA_HOME/hex/local-api.json` (o `~/.local/share/hex/local-api.json`) con `port`, `token`, `apiVersion` y `pid` opcional. El token se redacta en `Debug`.
- Autenticación: `Authorization: Bearer <token>`; en `/streams/{id}/...` además `X-Hex-Stream-Token`.
- `SseDecoder` parsea `data:` y comentarios `: keep-alive`, tolera CRLF y cortes de chunk en cualquier byte; los eventos son `StreamEvent::{Ready, Partial, Segment, Final, Error, Cancelled}` según `docs/streams.md` de Hex.
- Implementado: `HexClient` síncrono con `ureq` y WAV mono 16 kHz; `transcribe` y `run --wav` usan el Hex real. Próximo: lector SSE incremental mientras se envía audio (micrófono), luego ejecutor de acciones.

### Agente

- Un solo adapter inicial: HTTP OpenAI-compatible (`base_url`, `model`, `api_key_env` en TOML). El modelo se elige por config; no se hardcodea proveedor ni clave.
- El LLM no decide el tier ni el hash; solo propone una `Action` tipada que `core` valida.
- Los outputs de copy y tool schema se cubren con `insta`.

### UI, tray, audio y hotkeys (diferidos)

- **HUD**: `crates/familiar/src/hud/` implementado con `eframe`/`egui` 0.33 (ADR 0008/0009): ventana frameless/always-on-top/transparente, `HudView`, botones Talk/Stop/Confirm/Reject/Cancel. El motor corre en un hilo propio (`hud/engine/`), la UI solo dibuja y manda comandos. IPC loopback TCP portable (`src/ipc.rs`) con discovery file + token; CLI `familiar ptt|confirm|reject|cancel|status`. Hotkey global `global-hotkey` (Windows/macOS/X11); en Wayland se usan bindings del compositor contra la CLI. Tray pendiente.
- **Tray**: `tray-icon` multiplataforma detrás de un adapter chico.
- **Hotkeys/PTT**: seam de plataforma: Windows (`RegisterHotKey`/hook), macOS (Carbon/`CGEventTap`), Linux X11 (`global-hotkey`/XRecord), Linux Wayland (portal GlobalShortcuts o binding del compositor llamando a la CLI). Hyprland es un adapter Linux, no el centro de la UI.
- **Audio**: `cpal` multiplataforma (ya implementado para Linux; el mismo módulo sirve en Windows/macOS con adapters de formato/dispositivo si hace falta).
- **TTS**: implementado en el HUD con Piper local (`tts.rs`): speak asíncrono, voz configurable, player `pw-play`, stop que mata el child en vuelo. El HUD habla preview/confirmación y el resumen final; CLI todavía no habla.
- **i18n**: crate `familiar-i18n` con `Lang { En, Es }`, `Key` y diccionarios exhaustivos; default inglés, español por `language = "es"` o `FAMILIAR_LANG`. Todo texto de UI/CLI/prompt/summary pasa por `tr`/`trf`; los errores técnicos de bajo nivel siguen en inglés.

## Ejecutor de escritorio

`Desktop::execute(turn, &Action, &Authorization, now_ms)` re-verifica la aprobación
(acción, turno, ventana y un solo uso) y ejecuta según `DesktopConfig`:

- `dry_run = true` por defecto: devuelve `Outcome::DryRun` sin tocar la PC;
- `OpenApp` resuelve el `.desktop` y lanza `gtk-launch` sin shell;
- `Observe`/`FocusWindow`/`Click` usan `hyprctl`; `TypeText`/`KeyPress` usan `wtype`;
  `Click` además requiere `ydotool`; `DeleteFile` usa `gio trash`;
- `RunCommand` solo corre programas en `desktop.allowed_commands`, directo por
  `Command::new` sin shell; todo lo demás devuelve error explícito.

## Seguridad y privacidad

- Todo lo que el agente ve es input no confiable (prompt injection). Las defensas fuertes viven en código: policy de tiers, allowlist/denylist, aprobación ligada a argumentos, límites de alcance.
- El preview muestra acción, objetivo y consecuencia en lenguaje humano; nunca JSON crudo.
- Audio y frames de pantalla efímeros; historial y audit log explícitos y borrables.
- Permisos pedidos uno por vez con explicación y estado visible.

## Estrategia de tests

- `proptest`: parser SSE con cortes arbitrarios; invariantes de la máquina con secuencias aleatorias de eventos.
- `insta`: snapshots de `ActionPreview` (y próximamente del tool schema del agente).
- Unitarios por transición concreta: confirmación, expiración, pausa, barge-in, rechazo, reinicio.
- La interfaz de `core` es la superficie de test: no se testea su implementación interna.
