# [Bug 0703](./0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md): eess-ts sends a node's whole file with every call about it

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

Designed and prototyped by [spike 0706](../spikes/0706-where-the-engine-redoes-a-calls-work.md): parsing
and walking the file is 85 to 98% of the engine's time for a node in a 137 kB file, and sending it again
another 0.5 to 1.5 ms of the host's. Each handle keeps a store of the files the host names: the `$node`
names its file by an id per ts-morph file object and a version that rises when the file's text changes;
the text travels once per handle and version; the engine answers `heldMissing` for a file it no longer
keeps and the host sends it again, as eess-ts's `heldProjects` does (finding 5616). Each reading of a
file (its walk, its facts, a name table per node kind, an index of its line breaks and wide characters)
is made once and kept beside its text; the store is trimmed by `Arrivals::trim_grown` under a bound,
each file weighed at what its readings hold (about 21 bytes per byte of text, measured). The prototype's
answers equal today's on 25,103 of 25,103; a call costs 20 to 70 times less, flat in the file's size.

`extractCallbacks` is left out: it parses the file again with oxc, whose tree borrows its allocator, and
keeping it needs a new crate, `unsafe`, or a table of every call's callbacks per file; a decision of its
own.

## Verification

- [ ] Red first, on a count, through `@nielspeter/eess-ts`'s entry: the characters a call sends do not
      grow with the node's file (a node in a small and in a large file).
- [ ] Each of the six answers as today on every node of `packages/ts/src`, compared whole.
- [ ] The time per call measured before and after against 0.16.0.

Deferred: none
