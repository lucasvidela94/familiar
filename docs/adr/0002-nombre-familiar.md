# ADR 0002: nombre `familiar`

- Estado: aceptado
- Fecha: 2026-12-14
- Contexto: el proyecto se llamaba `hex-pilot`; el usuario lo rechazó y pidió investigar alternativas antes de crear el repo personal.

## Decisión

El proyecto, repo, binario y crates pasan a llamarse **familiar**:

- repo: `lucasvidela94/familiar`
- carpeta: `~/Code/labs/familiar`
- crates: `familiar-core` y `familiar`
- binario: `familiar`

## Razón

`Hex` viene del hechizo/embrujo (alemán `hexen`/`Hexe`; el nombre original es de Kit Langton, no de Anomaly). Un **familiar** es el espíritu compañero de una bruja: Hex es el hechizo, Familiar es quien lo ejecuta. Además `familiar` significa cercano/personal, que encaja con un agente local que escucha y actúa en tu escritorio.

Se descartaron:

- `cantrip`: hechizo menor, buen segundo candidato, pero más raro y ya usado en crates.io;
- `wisp`: evoca el HUD/lucecita, no tanto el agente que actúa;
- `daimon`: colisión con un framework de agentes Rust existente;
- `sigil`: colisión con el editor de ebooks Sigil;
- `fetch`, `imp`, `charm`, `hob`: colisiones fuertes en el ecosistema dev o significado poco claro.

`hex-pilot` se descartó por sonar a producto genérico y porque el usuario no lo quería.
