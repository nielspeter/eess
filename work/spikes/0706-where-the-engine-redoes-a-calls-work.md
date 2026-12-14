# [Spike 0706](./0706-where-the-engine-redoes-a-calls-work.md): where the engine redoes a call's work, and how `resolveLink` reaches stock

Run 2026-12-14 as two time-boxed spikes in parallel (two hours each; they used about 21 and 27
minutes), on `perf/per-call-resend` at 0fb3f207 and `bugs/eess-1.0-adopter-findings` at 6f0bb5d9. It
answers the two questions [spike 0702](./0702-what-a-function-called-outside-a-rule-costs.md)'s
reviews left open: why the engine is slower than stock on the functions of its cause 4 and on
[bug 0703](../bugs/fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md), and which of its
designs A and C brings `resolveLink` near eess-md 0.19.0 on the adopter's shape. It changes no source:
each spike prototyped in a worktree of its own, since deleted. Each answer of a prototype was compared
whole with the same build's without it.

## Method

Each call's time was split into the host's and the binding's by wrapping the binding's
`Engine.prototype.judge*` with a timer; the engine's share by replaying the host's captured requests
into `eess_seam::Engine` from Rust examples that also time each dialect's own steps. Compared with the
last TypeScript releases (eess 0.12.0, eess-md 0.19.0, eess-ts 0.16.0, eess-mermaid 0.10.0). The
machine was shared (1-minute load 1 to 8): variants ran back to back, three runs each, as ranges.

## Measured

**Every subject is redone or resent work, not the per-request floor** (a declined request: 6 to 8 µs,
1 to 15% of each call here).

### The engine parses again a text it already parsed

| subject                                                                                                                                 | stock, µs a call |                 0fb3f207, µs a call | where the engine's time goes                                                                           |
| --------------------------------------------------------------------------------------------------------------------------------------- | ---------------: | ----------------------------------: | ------------------------------------------------------------------------------------------------------ |
| eess-ts per-node functions, a 137 kB file ([bug 0703](../bugs/fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)) |        0.5 to 95 |                        772 to 2,050 | parsing and walking the file: 85 to 98%                                                                |
| eess-md `collectMentions`, a corpus document                                                                                            |         55 to 65 |                      1,609 to 1,789 | the document's Markdown parsed again (`tree_once`): about 75%; the pattern compiled again: 61 to 70 µs |
| eess-mermaid's reads of a held diagram                                                                                                  |        0.2 to 37 |                            47 to 72 | the diagram's text parsed again (`read_answer`): 85 to 90%                                             |
| eess-md: the first `#fragment` link into a document                                                                                     |    (part of 1.5) | up to 65,500 for a 1.37 MB document | the document parsed again for its headings: about 95 ms of a first pass on this corpus                 |

The last one is why [spike 0702](./0702-what-a-function-called-outside-a-rule-costs.md)'s A and C measured differently: the engine drops each document's tree
once loaded (`Parsed::read`, `lighten()`), and the first fragment link into it parses it again
(`Doc::root`). A's "+25–30 ms a select" was measured warm; C's "125–138 ms" cold and with a 1.88 MB
answer. Both pay the same cold cost, about 95 ms here.

### What is sent again

- **A links select** answers 7.5 MB for 9,640 links (781 bytes a link): each link's document (32%),
  block path (21%), block (20%) and section path (14%) written out again, for 733 documents and 5,773
  blocks; the host then writes each view back to JSON to count alike elements. A repeated select of one
  held corpus costs 143 to 180 ms where 0.19.0 took 2 to 9 ms.
- **`formatViolations*`** over 100 violations: 279 to 581 µs (0.12.0: 18 to 58). The violations are
  parsed twice (to a `Value`, then to `Violation`s), the JSON report is built as a tree of values, and
  the answer text is escaped into the answer line.

## Designs, prototyped

- **A per-handle store of the texts the host names by version, each dialect's parse kept beside the
  text** ([bug 0703](../bugs/fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md)'s prototype, for eess-ts): the `$node` names its file by an id per ts-morph file
  object and a version that rises when the text changes; the text travels once per handle and version;
  the engine answers `heldMissing` for a file it no longer keeps and the host sends it again, as eess-ts's
  `heldProjects` already does (finding 5616). Trimmed by `Arrivals::trim_grown` ([bug 0699](../bugs/fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)'s), weighed at
  about 21 bytes per byte of text, measured. Answers equal on 25,103 of 25,103; per call 20 to 70 times
  faster on a first pass, flat in the file's size: `getElementName` 29 to 30 µs (0.16.0: 2.9 to 3.6),
  `createViolation` 20 to 22 (94), `cyclomaticComplexity` 32 to 40 (41 to 43), `linesOfCode` 20 to 22
  (21), `buildFingerprint` 36 to 45 (44 to 74). `extractCallbacks` stays at 253 to 265 µs (1.3 to 1.5):
  it parses the file again with oxc, whose tree borrows its allocator, and keeping it is a decision of
  its own (a new crate, `unsafe`, or a table of every call's callbacks per file).
- **A document's headings read at load,** before its tree is dropped: about 15 lines. Load time
  unchanged within noise (594 to 616 ms against 577 to 634); engine memory estimated at 0.5 MB on this
  corpus, not measured. Today's path gains too: the adopter's first identify phase falls from 420–449
  to 324–350 ms.
- **`resolveLink`: C's kept answers with A's compact encoding** (each distinct target once, its path
  only) **and a bounded doubling batch** (the documents resolved in one request: at most twice those
  asked less those resolved), with the headings read at load. Total ms on the adopter's shape:

  |                          | first pass | later passes |
  | ------------------------ | ---------- | ------------ |
  | C-compact, bounded       | 257 to 283 | 204 to 229   |
  | A, with headings at load | 234 to 265 | 232 to 262   |
  | 0.19.0                   | 219 to 260 | 90 to 123    |

  A is faster on the first pass by 10 to 25 ms and costs every links select 20 to 130 ms whether it
  resolves or not; C-compact costs a caller who resolves one link 1.6 to 4.3 ms and holds 163 bytes a
  link (A: 108), only for documents asked about. Pure doubling over-reads (ten scattered calls resolved
  1,023 documents); the bounded rule does not. Still slower than a call per link: 1,000 calls into
  1,000 documents (144 to 558 ms against 86 to 99), to be closed in the build by shrinking the batch
  while misses outnumber hits. Answers equal on 19,360 compared whole, each handed-out answer mutated
  between passes.

What is left of the gap on the adopter's shape is mostly the links select (155 to 200 ms each time).

## Recommended

1. Record, grouped by root cause, and fix each with a red test:
   [bug 0703](../bugs/fixed/0703-eess-ts-sends-a-nodes-whole-file-with-every-call-about-it.md) (the store,
   for eess-ts), [bug 0707](../bugs/fixed/0707-eess-md-parses-again-a-document-it-holds.md) (eess-md's
   headings at load, and `collectMentions`' parse and pattern),
   [bug 0708](../bugs/fixed/0708-eess-mermaids-reads-of-a-held-diagram-parse-it-again.md),
   [bug 0709](../bugs/fixed/0709-a-links-select-writes-each-links-document-and-block-again.md) and
   [bug 0710](../bugs/fixed/0710-formatviolations-reads-the-violations-twice.md).
2. `resolveLink` as C-compact with the bounded batch, and a repeated select kept per held corpus and
   plan, are kept answers: they wait for the budget's decision on one kept-answers mechanism
   ([spike 0702](./0702-what-a-function-called-outside-a-rule-costs.md)'s review, item 2) and are built from its plan.
3. `extractCallbacks`' kept oxc tree, and what a report function may cost against the 2× budget
   (`formatViolations*` cannot cross to the engine and back within it), are the maintainer's to decide.

**Decided, 2026-12-14:** `resolveLink`'s kept answers were built ahead of the budget's ADR, the
maintainer wanting the fix with the adopter
([bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)),
on the kernel's one mechanism for kept answers; the ADR remains
[spike 0702](./0702-what-a-function-called-outside-a-rule-costs.md)'s recommendation 1.

## Not measured

The headings' engine memory (estimated); a Python host; the recorded conformance cases and eess's own
suites against the prototypes (their answers were compared on this repository's sources instead);
eviction under callers that interleave many files.
