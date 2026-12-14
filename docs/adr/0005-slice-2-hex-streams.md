# ADR 0005: slice 2, cliente real de Hex `/streams` con WAV

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: reemplazar la entrada manual por el motor real de Hex local y validar el contrato `/streams` contra el Hex instalado.

## Decisión

- `hex/client.rs`: `HexClient` síncrono con `ureq`, descubierto por `local-api.json`; implementa `POST /streams`, `POST /streams/{id}/audio`, `GET /streams/{id}/events`, `POST /streams/{id}/finish` con `Authorization: Bearer` y `X-Hex-Stream-Token`.
- `hex/wav.rs`: lee WAV con `hound` 3.5.1 (misma crate que usa Hex), exige mono 16 kHz PCM 16 o float 32 y lo codifica a `f32le`; los chunks de audio son de 100 ms (6400 bytes).
- `transcribe_wav`: crea stream, empuja todos los chunks y llama `finish`; `events` queda disponible y parsea el SSE con el `SseDecoder` existente (para el futuro lector en vivo).
- CLI: `familiar transcribe archivo.wav` (solo transcribe) y `familiar run --wav archivo.wav` (transcribe y sigue con el agente/dry-run).
- Errores de Hex y WAV se agregan a `AppError`; no se toca el core.

## Dependencias

- `hound` 3.5.1 (Apache/MIT) para leer WAV. `ureq` ya estaba del slice 1.

## Verificación

- Tests con servidor falso: `hex_flow.rs` verifica paths, auth bearer, stream token, body del create, tamaño del chunk de audio, finish y parseo SSE de events.
- Prueba real contra Hex 3.7.0 instalado (`apiVersion=2`, modelo `cohere_transcribe`, `streams=true`): `familiar transcribe /tmp/opencode/front16k.wav` devolvió `Front-Center.` (WAV de ALSA convertido con ffmpeg a 16 kHz mono).
- `familiar run --wav ...` transcribió y luego falló explícitamente por falta de `DEEPSEEK_API_KEY`, como se esperaba sin key.

## Límites actuales

- El WAV debe venir en 16 kHz mono; no hay resampling todavía.
- `events` lee el stream completo (post-finish); para micrófono en vivo se agregará un lector incremental que consuma eventos mientras se envían chunks.
- `finish` usa la respuesta JSON como fuente del texto final; el texto de `final` en SSE es equivalente.
