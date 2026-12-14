# Bug 0708: eess-mermaid's reads of a held diagram parse it again

## Status

- **State:** Draft — measured by [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md), 2026-12-14.
- **Severity:** Low — answers are right; each read costs 47 to 72 µs where 0.10.0 read a field.
- **Origin:** self-found · [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14

## Symptom

Per call, µs, eess-mermaid 0.10.0 against this branch: `parseDirectives` 0.34–0.43 against 48.0–53.7;
`validateReferences` 1.25–37.4 against 46.6–58.1; `collectClasses` 1.4–2.8 against 58.0–71.8;
`collectRelationships` 0.23–0.39 against 47.3–60.8.

## Reproduction

```js
import { parseClassDiagram, collectClasses } from '@nielspeter/eess-mermaid'
const tree = parseClassDiagram('classDiagram\n  class A\n  class B\n  A --> B\n')
const t = process.hrtime.bigint()
for (let i = 0; i < 1000; i++) collectClasses(tree)
console.log(Number(process.hrtime.bigint() - t) / 1e3 / 1000, 'µs a call')
```

## Root cause

Each read sends the diagram's text to the engine (`{ op: 'read', what, text }`,
`packages/mermaid/src/native.ts:98`), which parses it again (`read_answer`: 85 to 90% of the call).
The host already holds the parsed tree; 0.10.0 read the tree's fields.

## Fix

Answer the four reads with the parse, which already has the diagram parsed, and keep them with the
tree the host holds; hand a fresh copy per call, as 0.10.0 built fresh arrays. A read then makes no
request.

## Verification

- [ ] Red first, on a count through `@nielspeter/eess-mermaid`'s entry: a read of a parsed diagram
      makes no request.
- [ ] Every read answers as before, compared whole, over the repository's diagrams and the recorded
      cases; a caller that changes an answer does not change the next.

Deferred: none
