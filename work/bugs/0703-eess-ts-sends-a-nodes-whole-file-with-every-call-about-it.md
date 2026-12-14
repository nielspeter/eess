# Bug 0703: eess-ts sends a node's whole file with every call about it

## Status

- **State:** Draft — reproduced 2026-12-14 on `perf/per-call-resend` (bugs [0699](./fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md) and [0700](./fixed/0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md) fixed).
- **Severity:** High — six functions an adopter calls per node cost in proportion to the node's file,
  not the node: up to about 2,900 times eess-ts 0.16.0 in a large file.
- **Origin:** self-found · [spike 0702](../spikes/0702-what-a-function-called-outside-a-rule-costs.md), cause 2.
- **Reported:** 2026-12-14

## Symptom

`getElementName(node)` on this repository's `packages/ts/src`, 300 calls on one node, this branch's
build against eess-ts 0.16.0:

| the node's file    | 0.16.0, µs a call | this branch, µs a call |
| ------------------ | ----------------: | ---------------------: |
| 586 characters     |               0.5 |                   24.2 |
| 137,056 characters |               0.6 |                1,735.4 |

[Spike 0702](../spikes/0702-what-a-function-called-outside-a-rule-costs.md) measured the same shape for `createViolation`, `cyclomaticComplexity`,
`linesOfCode` and `extractCallbacks` (the last sends the text twice).

## Reproduction

```js
import { project, getElementName } from '@nielspeter/eess-ts'
const p = project('packages/ts/tsconfig.json')
const files = p.getSourceFiles().filter((f) => f.getFunctions().length > 0)
files.sort((a, b) => a.getFullText().length - b.getFullText().length)
for (const f of [files[0], files.at(-1)]) {
  const n = f.getFunctions()[0]
  const t = process.hrtime.bigint()
  for (let i = 0; i < 300; i++) getElementName(n)
  console.log(f.getFullText().length, Number(process.hrtime.bigint() - t) / 1e3 / 300, 'µs a call')
}
```

## Root cause

`nodeArg` (`packages/ts/src/native-call.ts:75`) writes a node as `{ $node: { file, text, kind, start,
end } }`, `text` being the node's whole file (`getFullText()`), and the engine reads that text again for
every call. Six call sites send a single node this way: `getElementName` and `createViolation`
(`packages/ts/src/core/violation.ts`), `extractCallbacks` (`helpers/callback-extractor.ts`),
`cyclomaticComplexity` and `linesOfCode` (`helpers/complexity.ts`), and the smells' fingerprint
(`smells/fingerprint.ts`). eess-ts already answers other per-node questions once per file and keeps
the answer with the file while its text is unchanged (`askedOfFile`, `packages/ts/src/native-call.ts:117`, finding
5320; in batches over the project, finding 5705), and
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 sends
the engine's walk of each file to the host once per handle; these six were left sending it per node.

## Fix

A performance design, so a time-boxed spike first. Not sending the text again is half of it: the
engine also parses the whole file for every call (`Held`, `native/crates/eess-ts-native/src/called.rs:749`;
`element_name` reads the file's syntax tree whole), so the cost grows with the file however the text
arrives. The spike measures the split (encoding, crossing, parse, the function itself) and designs
where a file's parse is kept, its memory bound, and a reference whose life is the handle's (a handle
dropped on a fault, a project evicted). Candidates, both of the family's: the file's text held once
per handle and named by reference (the kernel's `heldData`), its parse kept by the text's hash under a
bound (as eess-md's link keeps parses, finding 4164); or each function answered once per file
(`askedOfFile`, `packages/ts/src/native-call.ts:117`), which fits a question asked of every node of a
file but not one asked of any node of any kind.

## Verification

- [ ] Red first, on a count, through `@nielspeter/eess-ts`'s entry: the characters a call sends do not
      grow with the node's file (a node in a small and in a large file).
- [ ] Each of the six answers as today on every node of `packages/ts/src`, compared whole.
- [ ] The time per call measured before and after against 0.16.0.

Deferred: none
