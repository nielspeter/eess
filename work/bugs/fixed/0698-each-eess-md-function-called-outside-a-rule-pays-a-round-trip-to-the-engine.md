# Bug 0698: each eess-md function called outside a rule costs a call into the engine that does the work again

## Status

- **State:** Fixed — 2026-12-14, on `perf/resolve-link-kept`: `resolveLink` with the default options
  answers from what the engine answered for every link of a batch of documents, kept per corpus; a
  call costs 1.6 to 2.4 µs after the first of its document, flat in the corpus's size. The other
  eess-md functions called outside a rule are the budget's
  ([spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md)).
- **Severity:** Medium — the answers are right and nothing passes falsely, but the release says
  "**Faster.**" (`docs/migrating-to-1.0.md:36`) with no qualification, and a function a caller calls in a
  loop is about 60 times slower per call than on 0.19.0. An adopter's whole corpus check went from
  4.47 s to 12.39 s with the same verdicts, while its other checks got faster (below, as reported), and
  it has parked its upgrade until this is fixed.
- **Origin:** inbound · an adopter upgrading from eess-md 0.19.0 to 1.0.0 (2026-12-14); measured here on
  this repository's own documents before filing.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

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
   [bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md), fixed.
2. The resolver rebuilt per call the documents index and the anchor sets stock built once per corpus:
   [bug 0700](./0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md), fixed.
3. **What this record keeps:** each eess-md function called outside a rule is one engine judgement
   (`packages/md/src/native-call.ts:19`): the call recorded as a plan, encoded, judged
   (`{"op": "judge", "kind": "call"}`) and decoded, once per call. Before this fix `resolveLink` was one
   (`resolveLink` in `packages/md/src/native-functions.ts`), one of 18 `nativeCall` sites. With 0699 and
   0700 fixed, a call costs, on this repository's 9,640 links, later passes of the loop:

   | where the time goes, µs a call            | after 0699 and 0700 |
   | ----------------------------------------- | ------------------- |
   | the whole call, from JavaScript           | 29 to 30            |
   | the engine through the Node binding alone | about 15            |
   | the engine alone (no binding)             | 12 to 13            |
   | of it, any `judge` request's handling     | about 8             |

   against 1.5 to 2.3 µs on 0.19.0. A first call on a link costs about 43 µs (work the engine does once
   per target). [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
   measurements (its section "A caller's combined predicates") took the bare crossing at 0.12 µs and ruled
   out batching across elements for a caller's own functions; what a function of eess's own, called in a
   loop outside a rule, may cost is decided by no record.

## Fix

Five changes, each its own record, the last this one's:

- the link walked every parse it keeps after every request:
  [bug 0699](./0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md);
- the resolver rebuilt per call what stock built once per corpus:
  [bug 0700](./0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md);
- a document's anchors were read by parsing it again:
  [bug 0707](./0707-eess-md-parses-again-a-document-it-holds.md);
- `resolveLink` found its document by a scan of the corpus: now `documentsByPath`
  (`packages/md/src/native-documents.ts`), one index per corpus, shared with the select's;
- **kept answers** (this record). The engine answers every distinct link of a batch of documents in one
  request (`resolveLinksOf`, `native/crates/eess-md-native/src/queries.rs`), through the resolver and
  writing `resolveLink` uses, each answer once; it vouches only for an answer read from the corpus
  alone, and any resolution that reaches a file outside the corpus, read now or read before, is not
  vouched for (`Corpus::resolve_vouched`, `native/crates/eess-md-native/src/resolve.rs`). The host keeps
  the vouched answers with the corpus in the kernel's one mechanism for kept answers (`KeptAnswers`,
  `packages/core/src/kept-answers.ts`, on `@nielspeter/eess/internal`): each as the engine's text, by the
  question's inputs as the engine reads them (the linking document it is sent, `external`, the URL),
  handed out as a fresh parse; cleared by `clearRegisteredCaches()`. Its one method, `answer`, runs the
  protocol. A batch is at most twice the documents asked of, counted in documents as sparse as those
  answered so far, less those answered: a pass in order doubles its batches however few documents hold
  links (300 documents with links in 1 of 10: 6 batches, not 30 requests), and scattered calls ask for
  about twice the documents they asked of. Asked singly, as before: options other than none or one
  empty object (what the engine refuses is still refused), a corpus made by hand, a link its document
  does not hold, an answer read outside the corpus.

**Shipped ahead of the budget's ADR** (2026-12-14, the maintainer: "I want to provide the fix to the
adopter"). [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
does not forbid it (its architect review: a host memo of a caller's predicates is what it rules out, and
a facts cache is out of its scope, undecided); the ADR that decides kept answers for every function, and
amends [ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s line that anything else left in TypeScript is a defect, is
[spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md)'s recommendation 1.

Measured, this repository's 9,640 links, a fresh process: a first pass 44 to 52 ms, later passes 20 to
22 ms (2.0 to 2.1 µs a call); 1.0.0 took 1,032 and 879 ms, 0.19.0 21 and 15 ms. Generated corpora of 11
to 3,001 documents: 1.55 to 2.41 µs a call on later passes (before: 57 to 292 µs, growing). The adopter's
rule shape (select, identify, identify again, correspondence), totals: 214 to 305 ms on this branch,
1,567 to 1,876 ms on 1.0.0, 86 to 217 ms on 0.19.0, verdicts identical; what remains is the select
itself ([bug 0709](../fixed/0709-a-links-select-writes-each-links-document-and-block-again.md)).

## Verification

- [x] Red first, on a count of the requests the library is handed, through `@nielspeter/eess-md`'s
      entry: `packages/md/tests/resolve-link-kept.test.ts` · `it('a pass over every link asks the engine a few times, not once a link')`
      (one request a link before the fix; now at most 6 batches for the fixture's 43 documents, and one
      request for each link read outside the corpus). The kernel's batch rule:
      `packages/core/tests/kept-answers.test.ts`. Sabotaged by hand on this branch, each red: nothing
      kept; the key without the linking document; without `external`; the key from the document object
      rather than what the engine is sent; one batch of everything; any options kept; a cached read
      outside the corpus vouched for; a file read outside not flagged; every answer vouched for.
- [x] `resolveLink`'s cost per call does not grow with the corpus's size, and is near 0.19.0's (above).
- [x] Every answer equals the one call gives, compared whole, two passes, each handed-out answer changed
      between: this repository's 9,640 links (0 differ); the edge corpus of fragment-only links, links to
      a sibling's name, `?q`, the empty URL and `../` (`it("each answer is the call's, compared whole, wherever the link is written")`
      in the same file); the engine's batch against its single call on every row
      (`cmd::serve::tests::resolve_links_of_answers_as_resolve_link_and_vouches_for_no_disk_read`).
- [x] An answer read outside the corpus, Markdown or not, follows the file:
      `it('an answer read from a file outside the corpus is asked again, and sees the file as it is')`;
      the oracle of the equality test is proven to ask the engine once a link.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: 1 — the other eess-md functions called outside a rule, each still a request a call: the budget
and its plan ([spike 0702](../../spikes/0702-what-a-function-called-outside-a-rule-costs.md),
recommendation 1).
