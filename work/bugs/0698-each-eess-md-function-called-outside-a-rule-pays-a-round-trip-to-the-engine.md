# Bug 0698: each eess-md function called outside a rule pays a round trip to the engine

## Status

- **State:** Draft — measured 2026-12-14 on `main` at a99a07e7 and on the published 0.19.0 and 1.0.0;
  no red test yet. Record only.
- **Severity:** Medium — the answers are right, but a function a caller calls in a loop is about 60 times
  slower per call than on 0.19.0: an adopter's rule that resolves each of about 12,000 links went from
  0.25 s to 6.3 s with the same verdict, and another from 0.12 s to 1.1 s.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14); measured here on
  this repository's own documents before filing.
- **Reported:** 2026-12-14

## Symptom

`resolveLink(link, corpus)` costs about 95 µs a call on 1.0.0, against about 1.6 µs on 0.19.0. Measured
on Linux with Node 24.22.0, over this repository's Markdown at `main` (`work/`, `docs/`, `adr/`: 733
files, 9,640 links), eess-md 0.19.0 (with eess 0.12.0) and 1.0.0 installed from npm, and `main`'s build:

| what                                                      | 0.19.0   | 1.0.0        | `main`       |
| --------------------------------------------------------- | -------- | ------------ | ------------ |
| `corpus()` over the 733 files                             | 6,105 ms | 597 ms       |              |
| `resolveLink` once per link (9,640 calls)                 | 15–25 ms | 901–1,044 ms | 891–1,095 ms |
| the same behind a memo keyed by the link's folder and URL | 14 ms    | 376 ms       |              |

The memo makes 2,567 calls in place of 9,640, and its answers equal a call per link on every link (kind,
target and fragment verdict). The corpus is built ten times faster on 1.0.0, which hides the loss in a
run that does little else.

## Reproduction

From the root of an eess checkout after `npm ci && npm run build`, save as `repro.mjs` and run
`node repro.mjs .`:

```js
import { corpus, links, resolveLink } from './packages/md/dist/index.js'
const c = corpus({ cwd: process.argv[2], roots: ['work/**/*.md', 'docs/**/*.md', 'adr/**/*.md'] })
const given = links(c).select({
  label: 'link',
  identify: (l) => ({ name: l.url, file: l.doc.file, line: l.line }),
})
const list = given.elements
const t = process.hrtime.bigint()
for (const l of list) resolveLink(l, c)
const ms = Number(process.hrtime.bigint() - t) / 1e6
console.log(
  list.length,
  'links',
  Math.round(ms),
  'ms',
  Math.round((ms * 1000) / list.length),
  'µs a call',
)
```

## Root cause

Each of eess-md's exported functions called outside a rule is one engine call
(`packages/md/src/native-call.ts:19`): planned as a rule step, sent across the seam, judged
(`{"op": "judge", "kind": "call"}`) and decoded, once per call. `resolveLink` is one
(`packages/md/src/native-functions.ts:197`), one of 18 `nativeCall` sites in that file. No record
decides this cost for a function a caller calls in a loop, and no changelog states it; [ADR-007](../../adr/007-isolate-ast-engine-boundary.md)'s
boundary is batch-first.

## Fix

Not designed. Candidates: a memo inside eess-md for the calls whose answer depends only on the corpus and
the arguments (a corpus is a snapshot), keyed as the measured memo is; a batched form (`resolveLinks`);
or the answer carried with the element a selection hands out. Each to be measured against the table
above, the target being 0.19.0's cost per call.

## Verification

- [ ] Red first: a bound measured on a fixture, for example `resolveLink` over the links of this
      repository's documents within a stated multiple of the corpus build's time, failing today.
- [ ] Every answer equals the unmemoised one (the comparison above, on every link).
- [ ] `npm run validate` green.

Deferred: none
