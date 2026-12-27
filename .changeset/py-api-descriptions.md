---
'eess-py': none
'@nielspeter/eess-binding': none
---

Each dialect's rule-writing API is described once, in `native/api/<dialect>.json`, in a format of its
own (`eess-api/1`), each type in eess's words beside TypeScript's text, and `npm run check:api` fails
where a description is not what the TypeScript builders say or a generated builder is not what its
description gives (plan 0686, tasks 75 to 78; ADR-027 clauses 2 and 3). eess-py's description is in the same format, and its generated builder is
unchanged. Nothing an adopter installs changes.
