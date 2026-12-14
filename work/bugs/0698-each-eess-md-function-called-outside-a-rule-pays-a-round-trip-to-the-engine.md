# Bug 0698: each eess-md function called outside a rule costs a call into the engine that does the work again

## Status

- **State:** Draft — measured 2026-12-14 on `main` at a99a07e7 and on the published 0.19.0 and 1.0.0;
  no red test yet. Record only.
- **Severity:** Medium — the answers are right and nothing passes falsely, but the release says
  "**Faster.**" (`docs/migrating-to-1.0.md:36`) with no qualification, and a function a caller calls in a
  loop is about 60 times slower per call than on 0.19.0. An adopter's whole corpus check went from
  4.47 s to 12.39 s with the same verdicts, while its other checks got faster (below, as reported), and
  it has parked its upgrade until this is fixed.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14); measured here on
  this repository's own documents before filing.
- **Reported:** 2026-12-14

## Symptom

`resolveLink(link, corpus)` costs about 95 µs a call on 1.0.0, against about 1.6 µs on 0.19.0. Measured
on Linux with Node 24.22.0, over this repository's Markdown at a99a07e7 (`work/`, `docs/`, `adr/`: 733
files, 9,640 links), eess-md 0.19.0 (with eess 0.12.0) and 1.0.0 installed from npm, and a99a07e7's
build:

| what                                      | 0.19.0   | 1.0.0        | a99a07e7     |
| ----------------------------------------- | -------- | ------------ | ------------ |
| `corpus()` over the 733 files             | 6,105 ms | 597 ms       |              |
| `resolveLink` once per link (9,640 calls) | 15–25 ms | 901–1,044 ms | 891–1,095 ms |

The corpus is built ten times faster on 1.0.0, which hides the loss in a run that does little else. A
caller can resolve each link once rather than once per use, but only with a key that holds the linking
document: a link that is only a fragment resolves against its own document, and a URL naming the
linking document itself (`a.md`, `a.md#x`, or `a` with `tryExtensions`, written in `d/a.md`) is a link
to itself there and to a document from its sibling `d/b.md`. Measured on a99a07e7's build:

```js
corpusFromText({ 'd/a.md': '# A\n\n## X\n\n[x](#x)\n', 'd/b.md': '# B\n\n[x](#x)\n' })
// resolveLink: d/a.md's #x is found; d/b.md's #x is absent: one folder and URL, two answers
```

On a two-document corpus of 10 links, a memo keyed by folder and URL gave 3 wrong answers, one keyed by
document for a fragment-only link and by folder and URL otherwise 2, and one keyed by the linking
document, `external` and the URL 0 (measured by a spike on 000a3f50). On this repository's 9,640 links
that last key has 4,835 distinct values and every answer equal to a call per link: 501 to 541 ms on
1.0.0 against 11 to 13 ms on 0.19.0.

**As the adopter measured it** (reported 2026-12-14, not measured here). Medians of three runs on one
idle machine (Apple M4 Max, macOS, Node 24.14.0), eess-md 0.19.0 with eess 0.12.0 against eess-md 1.0.0
with eess 1.0.0, verdicts and `examined` identical:

| what                                                                      | 0.19.0 | 1.0.0   |
| ------------------------------------------------------------------------- | ------ | ------- |
| its corpus check (a few dozen document schemas, each a corpus of its own) | 4.47 s | 12.39 s |
| its link check                                                            | 4.34 s | 1.49 s  |
| its tests                                                                 | 5.12 s | 2.06 s  |
| one rule, over 63 documents and every link in them                        | 0.25 s | 6.3 s   |
| one rule, over 26 READMEs and their links                                 | 0.12 s | 1.1 s   |

Both rules have one shape: `links(c).select({ label, identify })` whose `identify` calls `resolveLink`
and names each link by what it opens (the second relying on `not-in-corpus` and the target's `path`),
then `identify` again for each link to drop repeated pairs, then `correspondence({ left, right })
.should().beComplete({ direction: 'left-to-right' })`. Everything else the adopter runs is faster on
1.0.0; these two rules account for almost all of the 8 s.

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

Three causes, measured 2026-12-14 by replaying the host's captured requests into the seam's `Engine`
(no Node) and through the Node binding, and by profiling the reproduction:

1. After every eess-md request the link walked every parse it keeps, in every corpus:
   [bug 0699](./fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md), fixed.
2. The resolver rebuilt per call the documents index and the anchor sets stock built once per corpus:
   [bug 0700](./fixed/0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md), fixed.
3. **What this record keeps:** each eess-md function called outside a rule is one engine judgement
   (`packages/md/src/native-call.ts:19`): the call recorded as a plan, encoded, judged
   (`{"op": "judge", "kind": "call"}`) and decoded, once per call. `resolveLink` is one
   (`packages/md/src/native-functions.ts:197`), one of 18 `nativeCall` sites in that file. With 0699 and
   0700 fixed, a call costs, on this repository's 9,640 links, later passes of the loop:

   | where the time goes, µs a call            | after 0699 and 0700 |
   | ----------------------------------------- | ------------------- |
   | the whole call, from JavaScript           | 29 to 30            |
   | the engine through the Node binding alone | about 15            |
   | the engine alone (no binding)             | 12 to 13            |
   | of it, any `judge` request's handling     | about 8             |

   against 1.5 to 2.3 µs on 0.19.0. A first call on a link costs about 43 µs (work the engine does once
   per target). [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
   measurements (its section "A caller's combined predicates") took the bare crossing at 0.12 µs and ruled
   out batching across elements for a caller's own functions; what a function of eess's own, called in a
   loop outside a rule, may cost is decided by no record.

## Fix

Not designed: a design question, not a defect to patch. A spike measures the cost per call of every
eess-md function called outside a rule (and the other dialects' like functions) against 0.19.0, and
weighs, for speed, correctness and memory held: the answer carried with what a selection hands out; an
index of answers handed to the host per corpus; a cheaper call path for a pure function over held data;
a batched call form. Its recommendation is reviewed and decided (likely an amendment to [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) setting
a budget), and built from a plan, accepted against 0.19.0 per function in time and memory.

## Verification

- [ ] Red first: a bound on the work per call (engine calls, or work counted inside the engine), not on
      wall-clock time, which flakes in shared CI; red today.
- [ ] `resolveLink`'s cost per call does not grow with the corpus's size (the table above, 11 to 3,001
      documents), and is near 0.19.0's.
- [ ] Every answer equals the one call per link gives, compared whole (kind, target, fragment and its
      verdict), on this repository's links, on a fragment-only link in two documents of one folder, and
      on a link to a sibling's name (`a.md` in `d/a.md` and in `d/b.md`).
- [ ] `npm run validate` green.

Deferred: none
