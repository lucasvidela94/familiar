# UX spec (borrador operativo)

Basado en Skydive, Hex y la investigación UX de computer-use agents.

## Superficies

- **HUD**: píldora flotante arriba, arrastrable, no roba foco. Contiene waveform, parciales del dictado, estado, una línea de preview de acción y botón Stop.
- **Overlay**: cursor/dibujos/notas efímeras para acciones de pantalla; nunca modal.
- **Tray/estado**: Idle, Armed, Listening, Thinking, Acting, Confirming, Paused, Error.
- **Entrada**: push-to-talk por defecto; wake word opt-in; voz y texto en el mismo composer e hilo.

## Estados y feedback

| Estado | Visual | Sonido | Control |
| --- | --- | --- | --- |
| Idle | tray neutro | — | atajo, wake word, texto |
| Armed | aro discreto | cue corto | push-to-talk, desarmar |
| Listening | waveform + partial | — | soltar, tipear, cancelar |
| Thinking | "Pensando…" | — | seguir hablando, cancelar |
| Acting | cursor/overlay + paso actual | — | mouse/tecla -> Paused |
| Confirming | tarjeta con verbo, target y consecuencia | cue | confirmar/cancelar/cambiar |
| Paused | badge "Pausado" | — | retomar, cancelar |
| Error | tarjeta con causa y acción primaria | cue suave | reintentar, abrir permisos |

La transición a Listening y cualquier Stop deben sentirse en menos de 100 ms; el feedback local no espera al modelo.

## Confirmaciones

- Tiers determinísticos: lectura corre y se loguea; cambio pide una confirmación; alto impacto pide confirmación explícita.
- Copy con parámetros exactos y qué es irreversible. Un botón principal, uno secundario, sin opción preseleccionada; permitir cambiar el pedido.
- Aprobación ligada a `(turn, action_id)` y vencimiento (hoy 30 s en core). Timeout cae al lado seguro.
- Pausa durable: draft y tarea preservados; al reanudar no se re-ejecuta nada viejo.

## Barge-in y control

- Cualquier voz/tecla/click cancela TTS y trabajo en vuelo; el turno interrumpido queda en historial.
- Distinguir "callate" (parar voz) de "pará/cancelá" (parar tarea) y "confirmar" (aprobar).
- Stop siempre clickeable; Esc/Esc no pelea con el borrador de texto.

## Privacidad y confianza

- Indicador de micrófono visible; Armed distinto de Listening; nada de escucha silenciosa.
- Audio/frames efímeros; historial y audit log explícitos; botón de borrar memoria.
- Mostrar alcance (apps, pantalla, tools) y qué va a la nube; STT local vía Hex por defecto.

## Métricas del sujeto de pruebas

- Time-to-first-feedback, p50/p95 de fin de turno, barge-in latency, falsos positivos de wake word/día, % de acciones corregidas/rechazadas, tasa de aprobaciones apuradas y éxito en un golden set personal de tareas.
