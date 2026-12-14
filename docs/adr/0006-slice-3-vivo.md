# ADR 0006: slice 3, SSE incremental, micrófono y `listen`

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: pasar de WAV a audio vivo con Hex y mostrar parciales/segmentos mientras se envía sonido.

## Decisión

- `HexClient::open_events` abre `GET /streams/{id}/events` y lee el SSE en un thread propio, entregando `Result<StreamEvent, HexError>` por canal; `events` queda como helper que recolecta hasta `final`.
- `HexClient::heartbeat` renueva el lease de 10 s si no hay audio por 3 s.
- `audio/capture.rs`: captura con `cpal` 0.18 usando el dispositivo de entrada por defecto; soporta `f32`, `i16` y `u16`, mezcla a mono y manda frames por canal acotado (`sync_channel(64)`).
- `audio/resample.rs`: resampler lineal con estado, salida 16 kHz; testeado con identidad 16k, bajada 48k y consistencia entre cortes arbitrarios.
- `listen.rs`: `familiar listen [--seconds N] [--no-agent]` crea stream, captura, resamplea, empuja chunks de 100 ms, imprime parciales/segmentos de SSE, corta con Ctrl+C o `--seconds`, hace `finish` y sigue con el agente salvo `--no-agent`.
- CLI suma `Listen`; `session::load_config` queda compartido.

## Verificación

- Tests: 39 pasados (incluye resampler y SSE incremental).
- Prueba real con micrófono: `familiar listen --seconds 2 --no-agent` → `segmento: Ya te invitan.` / `transcripción: Ya te invitan.`.
- `just check-all` OK, límites de líneas ok, MSRV 1.88 OK.

## Pendiente

- Push-to-talk real por hotkey global (binding de Hyprland/Quickshell), HUD y ejecutor de acciones.
