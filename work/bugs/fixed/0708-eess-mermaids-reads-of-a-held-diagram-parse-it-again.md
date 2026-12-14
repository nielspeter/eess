# Bug 0708: eess-mermaid's reads of a held diagram parse it again

## Status

- **State:** Fixed — 2026-12-14, on `perf/held-texts-parsed-once`: a diagram's first read asks for every
  read of its grammar at once, kept with its tree; a later read asks nothing.
- **Severity:** Low — answers are right; each read costs 47 to 72 µs where 0.10.0 read a field.
- **Origin:** self-found · [spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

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
`packages/mermaid/src/native.ts:120`), which parses it again (`read_answer`: 85 to 90% of the call).
The host already holds the parsed tree; 0.10.0 read the tree's fields.

## Fix

The engine answers every read of one grammar at once (`classReads`, `erReads`,
`native/crates/eess-mermaid-native/src/plan.rs`). A tree's first read asks for them, and the host keeps
them with the tree it already keeps (`keptRead`, `packages/mermaid/src/native.ts`); a later read asks
nothing, and hands back a copy where it hands the value out as it is.

Not with the parse, as [spike 0706](../../spikes/0706-where-the-engine-redoes-a-calls-work.md)
proposed: answering the reads with every parse cost each parse about 20% more (about 400 µs against
330 in the engine, for a 20-class diagram, measured), paid by a caller that never reads. Asked at the
first read, a parse costs what it did; the first read of a parsed tree costs about 225 µs, where one
read alone costs about 120 to 140 µs, so it pays from a tree's second read. A `diagram()` project read
before its tree is parsed is asked singly, as before (172 µs), and parses nothing: its tree's kept reads
are taken once its `ast` was read.

This is a kept answer, in the store of trees eess-mermaid already keeps (`trees`): the engine's answer
for a tree it parsed, which no one changes. It is to converge on the kernel's one mechanism for kept
answers with the others ([spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md)'s
review, item 2).

Measured, a 20-class diagram, 2,000 reads each: `parseDirectives` 1.6 µs, `validateReferences` 0.8,
`collectClasses` 3.6, `collectRelationships` 1.3 (0.10.0: 0.1, 3.2, 7.3, 0.8; before, 47 to 72 µs
each). `parseClassDiagram` itself costs 408 µs a call against 0.10.0's 203: not this bug's, and within
twice 0.10.0's.

## Verification

- [x] Red first, every request handed the library seen, through `@nielspeter/eess-mermaid`'s entry:
      `packages/mermaid/tests/reads-of-a-parsed-diagram.test.ts` (each read asked before the fix; one
      request for a tree's reads after it, none for a parse; an unparsed project's read parses
      nothing). Sabotaged by hand: reads not kept, and no copy handed out, each red. The plan schema
      names the two new reads (`native/conformance/eess-plan-1.schema.json`, [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3).
- [x] Every read answers as before: `plan::tests::a_grammars_reads_answer_each_read_as_the_read_does`
      compares each kept read with the read itself; eess-mermaid's suite (164 tests) and the crate's
      recorded cases pass; a caller that changes an answer does not change the next (the same test
      file).

Deferred: none
