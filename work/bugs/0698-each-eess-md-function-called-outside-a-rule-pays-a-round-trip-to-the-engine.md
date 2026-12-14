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
caller can resolve each link once rather than once per use, but a memo keyed by the link's folder and
URL is not sound: a link that is only a fragment resolves against its own document, so two documents of
one folder share the key and differ in the answer. Measured on a99a07e7's build:

```js
corpusFromText({ 'd/a.md': '# A\n\n## X\n\n[x](#x)\n', 'd/b.md': '# B\n\n[x](#x)\n' })
// resolveLink: d/a.md's #x is found; d/b.md's #x is absent: one key, two answers
```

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

Each of eess-md's exported functions called outside a rule is one engine call
(`packages/md/src/native-call.ts:19`): planned as a rule step, judged (`{"op": "judge", "kind":
"call"}`) and decoded. `resolveLink` is one (`packages/md/src/native-functions.ts:197`), one of 18
`nativeCall` sites in that file. The time is the engine's work in each call, not the crossing or the
JavaScript around it. A CPU profile of the reproduction (`node --cpu-prof`, 2,085 ms sampled, the
corpus's build among it) puts 1,724 ms in `judgedOn` (`packages/core/src/native-seam.ts`), which is the
call into the library, and under 150 ms in planning, asking and decoding in JavaScript; a call into the
library that does nothing costs 0.12 µs
([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s section "A
caller's combined predicates"). Each call's cost grows with the whole corpus, where it needs one link and one target. Measured on
a99a07e7's build with `corpusFromText` corpora of one shape (each document two links, one to the next
document's heading, one to a README), 2,000 calls after 50 to warm:

| documents in the corpus | µs a call |
| ----------------------- | --------- |
| 11                      | 57        |
| 101                     | 59        |
| 1,001                   | 123       |
| 3,001                   | 292       |

So about 55 µs a call is fixed, and about 0.1 µs a call for every document of the corpus: each call
does work in proportion to the corpus, which 0.19.0 did once. Which work (the corpus's index, its
documents, its anchors, read again for each call) is not yet found. That
section ruled out batching across elements for a caller's own functions, whose every call is
observable; `resolveLink` is eess's own function, which no record decides.

## Fix

Not designed. First measure what each call does again in the engine (reading the corpus's handle, the
document's links, the index). Then, candidates: keep that work across calls on one corpus (a corpus is a
snapshot); a memo inside eess-md, keyed by the linking document for a fragment-only link and by its
folder and URL otherwise; a batched form (`resolveLinks`); or the answer carried with the element a
selection hands out. Each measured against the tables above. The target is 0.19.0's cost per call (about 1.6 µs), and a cost
that does not grow with the corpus: the adopter will time its corpus check again on the release that
fixes it.

## Verification

- [ ] Red first: a bound on the engine's work per call (calls into the engine, or work counted inside
      it), not on wall-clock time, which flakes in shared CI; red today.
- [ ] `resolveLink`'s cost per call does not grow with the corpus's size (the table above, 11 to 3,001
      documents), and is near 0.19.0's.
- [ ] Every answer equals the one call per link gives, compared whole (kind, target, fragment and its
      verdict), on this repository's links and on a fragment-only link in two documents of one folder.
- [ ] `npm run validate` green.

Deferred: none
