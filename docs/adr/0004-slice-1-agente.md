# ADR 0004: slice 1, agente OpenAI-compatible y dry-run

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: primer lazo vertical `familiar run "<texto>"` → agente → preview/confirmación en terminal.

## Decisión

- Cliente HTTP síncrono con `ureq` 3.6 (`json`, `native-tls`), igual que Hex usa `ureq` para su red. Evita meter tokio/reqwest en este slice; el SSE de Hex se hará después y puede compartir el mismo cliente.
- El agente se llama por `POST {base_url}/chat/completions` con una herramienta `propose_action` cuyo JSON Schema coincide con `Action` de `familiar-core`. Si el modelo no llama la herramienta, se acepta un JSON en `content` como fallback.
- El modelo no decide riesgo ni ejecuta: `session.rs` pasa la `Action` por `Event::PlanReady` y la máquina de `core` pide confirmación, vence o ejecuta según `RiskTier`.
- En este slice `Execute` es **dry-run**: imprime la acción y emite `ActionFinished`; el ejecutor real llega con allowlist/confirmación en un slice posterior.
- `clock::now_ms()` es el único borde que lee el reloj del sistema, con `#[allow(clippy::disallowed_methods, reason = "...")]`; `core` sigue recibiendo `now_ms` como dato.
- Tests de integración con un servidor HTTP falso sobre `TcpListener` (sin dev-dependency extra) que verifica request, auth header, tool schema y parsing; snapshots `insta` del schema y del prompt.

## Dependencias y licencias

- `ureq` 3.6 con `native-tls` (openssl del sistema en Linux) trae `webpki-root-certs` con licencia `CDLA-Permissive-2.0`; se agregó a la allowlist de `deny.toml`.
- No se agregó `reqwest` ni runtime async todavía.

## Consecuencias

- `familiar run "abrí Firefox"` funciona contra cualquier endpoint OpenAI-compatible configurado en `~/.config/familiar/config.toml` (o defaults `deepseek`), requiere la API key en la variable indicada y pide confirmación por terminal.
- Acciones de solo lectura se muestran como dry-run sin confirmación; las reversibles y de alto impacto muestran preview, riesgo y vencimiento.
- Próximo slice: cliente real de Hex `/streams` con WAV y luego ejecutor de acciones/HUD.
