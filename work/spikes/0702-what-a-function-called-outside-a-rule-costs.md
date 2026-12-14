# Spike 0702: what a function called outside a rule costs, and how eess keeps it cheap

Run 2026-12-14 as four time-boxed spikes in parallel (two hours each), on `bugs/eess-1.0-adopter-findings`
at 000a3f50, with [bug 0699](../bugs/fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md)
and [bug 0700](../bugs/fixed/0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md)
fixed. It answers [bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)'s
Fix question and brings back a design for the maintainer's decision ("Decided" is theirs). It changes
no source: each spike prototyped in a worktree of its own, since deleted.

## The question

eess-md 1.0.0's `resolveLink` costs 91 to 96 µs a call where 0.19.0 took 1.5 to 2.3, and an adopter's
corpus check went from 4.47 s to 12.39 s ([bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)). With bugs [0699](../bugs/fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md) and [0700](../bugs/fixed/0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md) fixed it costs 29 to
30 µs. What does a function called outside a rule cost across the family, why, and what design makes
it fast, correct and low in memory, within
[ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) and
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)?

## Method

- **A:** the answer carried with what a selection hands out. The engine resolves each link it selects;
  `resolveLink` on such a link answers from that.
- **B:** the floor of one call through the seam. Where the 29 µs goes, and the cheapest call path.
- **C:** answers amortised across calls. A per-corpus index of answers, a memo, a batched call.
- **D:** the inventory of every function the family exports for use outside a rule, each timed on its
  last TypeScript release, 1.0.0 and 000a3f50; and a budget.

Inputs: this repository's `adr/`, `docs/` and `work/` at origin/main a99a07e7 (733 Markdown files,
9,640 links), `packages/ts/src` for eess-ts, and generated corpora of 300 and 3,000 documents. Answers
were compared whole (kind, target, the document, the fragment and its verdict). **The machine was
shared and loaded** (load average 3 to 31 on 12 cores): each spike compared its variants interleaved
and quotes ranges or quiet rounds, and ratios held across rounds. Absolute numbers are to be measured
again on an idle machine before any of them is written into an ADR. Some of D's 000a3f50 runs (the
scaling and eess-crossvalidate columns) ran on a library rebuilt mid-run by the testing work on bugs
[0699](../bugs/fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md) and [0700](../bugs/fixed/0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md), which changed nothing a timing reads.

## Measured

### Where one `resolveLink` call's time goes (B, 000a3f50)

| stage                                                                | µs a call |
| -------------------------------------------------------------------- | --------: |
| JavaScript: the call recorded as a plan                              |      ~4.3 |
| JavaScript: the request encoded (the 842-byte link in it)            |      ~2.8 |
| JavaScript: the environment read and sent (`envOf`)                  |      ~1.8 |
| JavaScript: the answer decoded; arguments copied; the document found |        ~5 |
| Node binding: the strings converted                                  |    ~2–2.4 |
| engine: two reads of `/proc/self/statm` for the trim policy          |   3.7–4.6 |
| engine: the request parsed                                           |   3.3–4.4 |
| engine: the resolution itself                                        |   1.8–2.3 |
| engine: the answer written                                           |   1.2–1.6 |
| engine: the judgement's frames                                       | 0.07–0.10 |

The resolution itself costs what 0.19.0's whole call did. One request carrying a trivial call costs
about 4.5 µs inside the engine at the least; **no design that makes one request per call reaches
0.19.0**.

### The family (D)

37 of 55 calls measured are over the budget proposed below on 000a3f50, as on 1.0.0. Four causes cover
every overrun, each counted rather than inferred from time:

1. **A request per call, at a fixed envelope.** The cheapest request the engine answers (declined at
   once) costs 6.5 to 7.0 µs through the binding. A one-line function costs 11 to 25 µs: `cleanValue`
   16 to 19 (0.19.0: 3), `diagramKind` 15 to 22 (0.10.0: 1.2), `parseFeature` 20 to 25 (0.9.0: 2 to 3),
   `isExcludedByComment` 12.5 to 15.6 (0.12.0: 0.08).
2. **What the engine holds is sent again.** eess-ts's node helpers send the node's whole file text with
   every call (`nodeArg`, `packages/ts/src/native-call.ts:75`): 44 kB a call here, and the cost grows
   with the file. `getElementName` costs 31 to 36 µs in small files and 305 to 341 µs in the largest
   (0.16.0: 0.5 to 0.7 flat); `cyclomaticComplexity` 68 to 1,015 µs. The kernel sends `cwd` and the
   whole environment with every request (`envOf`, `packages/core/src/native-seam.ts:643`; 4.1 kB here,
   7.5 to 8 µs a request); `isCI()` costs 80 to 129 µs (0.12.0: 1 to 4).
3. **Nothing is kept between calls on the same held data.** `getSourceFiles()` costs 160 to 206 ms on
   every call (0.16.0: 0.5 to 0.9 ms); the first read of an eess-md document's `root` 1.1 to 2.2 ms (a
   field read on 0.19.0); a predicate's first `test()` per element 17 to 25 µs (0.06 to 0.23).
4. **The engine does more work per call than stock did.** `collectMentions` 1.6 to 1.9 ms a call (0.19.0:
   63 to 166 µs); `formatViolations*(100)` 266 to 648 µs (16 to 60); eess-mermaid's reads of a held tree
   46 to 71 µs (0.24 to 4). C and A add: the engine's first resolution of a target costs about 19 µs
   more cold than warm (anchor sources); one `links(c).select()` of 9,640 links costs about 200 ms where
   a repeated select took 3 to 8 ms on 0.19.0.

Memory is not where the budget breaks: the whole eess-md workload peaked at 552 MB on 000a3f50 against
919 MB on 0.19.0.

### Ways to `resolveLink` near 0.19.0 (A, B, C)

µs a call on later passes over the 9,640 links unless named; every variant gave answers equal to a call
per link on all of them.

| design                                                                                              | `resolveLink`                                                | who pays                                                                         | memory held                                |
| --------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ | -------------------------------------------------------------------------------- | ------------------------------------------ |
| 0.19.0                                                                                              | 1.4–2.3                                                      | —                                                                                | —                                          |
| 000a3f50                                                                                            | 27–30                                                        | —                                                                                | —                                          |
| B: cheaper call (statm read kept open, arguments written directly, a call door with no environment) | 19.4–20.6; ~14 with a selected link named by reference       | every call of every dialect gains; nobody pays                                   | ~100 MB less peak (less garbage)           |
| A: the answer carried with the selection (eager)                                                    | 1.0 on selected links                                        | every `links().select()`: +25–30 ms on 9,640 links (+15%)                        | +78 B a selected link, with its selection  |
| C: a memo keyed by the exact input (document, `external`, URL)                                      | 1.7–2.2 after the first call per key; 32 on a first          | the caller only                                                                  | ~220–260 B a distinct key, with its corpus |
| C: a per-corpus index of answers, one engine call                                                   | 1.0–2.8 after a first call of 42–59 ms warm, 129–173 ms cold | the caller only; one call on a 3,000-document corpus costs 402 ms instead of 2.4 | ~240–280 B a link, with its corpus         |

What each leaves:

- **A** helps only links a selection handed out, with the default options; a link read from a document
  or built by hand keeps the call. Every select pays, whether or not it resolves. A lazy form (asking on
  first use) runs the selection again, calling the caller's own predicates twice, which [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s
  section "A caller's combined predicates" rules out.
- **C** helps any link of a loaded corpus with the default options, and costs nothing until called. The
  memo does not help a link asked once, the adopter's shape; the index does, at a cliff for a caller who
  asks few links, which an index built only after a number of misses removes. A caller's `anchorRule`
  or any other option bypasses both.
- **Staleness.** A file outside the corpus is read from disk at every call on 1.0.0; 0.19.0 cached it per
  corpus. A and C both freeze it, as 0.19.0 did, unless the engine marks an answer that read such a file
  and the host does not keep it (proposed by C, not prototyped). This repository has none.
- **A sound key.** The answer depends on the linking document, not only its folder: a fragment-only link
  resolves against its document, and `a.md` written in `d/a.md` is a link to itself while the same URL
  in `d/b.md` is a link to a document. On a two-document corpus a folder-and-URL key gave 3 wrong
  answers of 10, the key [bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md) first drafted 2, and the exact input 0 (C). The workaround given to
  the adopter was corrected.

## Recommended, for the maintainer's decision

1. **A budget for a function called outside a rule, as an amendment to [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)** (D drafted the text: the
   appendix). Every function a package exports for use
   outside a rule is on one list checked against its exports. On that list, gated in CI by counts, never
   by time: at most one request a call, none for an answer the host holds; a request names what the
   engine holds and does not grow with a held file, a corpus or the environment; the engine parses,
   indexes and walks nothing it holds unchanged; the counts are flat in what the call does not read.
   Outside CI, before each release, a parity run against the previous release (and the last TypeScript
   release until a function meets it) holds each call to twice that cost, or that cost plus 5 µs, and
   peak memory to 1.25 times. A budget never decides a verdict
   ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)).
2. **Build in this order, each task red first on a count:**
   1. The instrument: request and byte counters in the seam (`@nielspeter/eess/internal`), and one
      `requests-per-call` test per function, driven through each package's entry.
   2. Cause 2, no resend: eess-ts names a node's file by reference; the kernel sends the environment
      once per handle, not per request. The largest multipliers (up to 237 times over budget).
   3. B's cheaper call: the statm read kept open (every request of every dialect), a call's arguments
      written directly with a differential against the recorder, a call door without environment that
      still carries it in a mutants build. About 30% off every call.
   4. Cause 3 for `resolveLink`: C's memo keyed by the exact input, with a per-corpus index built after a
      number of misses and the engine's mark for answers that read outside the corpus. Chosen over A:
      it costs nothing to a caller who never resolves, covers links not from a selection, holds memory
      only for what is asked, and generalises to the other per-corpus functions D lists. Then the same
      shape where D found it (`getSourceFiles()` per project, `doc.root` per document).
   5. Cause 4, each its own bug: `collectMentions`, `formatViolations*`, eess-mermaid's tree reads, a
      target's cold first resolution, a links select's cost.
3. **Python** ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)): every step above is engine-side or host data; the memo and index are about 40
   lines of host logic per host, keyed by data alone (no rule of resolution in the host), so the generator can emit them.
   Python's `json` costs about 5 µs each way for a 750-byte request (B), so naming held values by
   reference matters more there.

## What is not answered

- A's select-time resolution added 25 to 30 ms for 9,640 links; C's index cost 29 to 38 ms warm and 125
  to 138 ms cold for 4,835 answers. The difference was not explained within the time box; the build of
  step 2.4 measures it first.
- A request no dialect reads costs more inside the engine (6.4 µs) than a `cleanValue` call (4.5) (B).
- The whole programme against an idle machine, and each dialect's memory beyond eess-md's.

**Decided, 2026-12-14:** `resolveLink`'s kept answers were built ahead of the budget's ADR, the
maintainer wanting the fix with the adopter
([bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)),
on the kernel's one mechanism for kept answers; the ADR remains
[spike 0702](./0702-what-a-function-called-outside-a-rule-costs.md)'s recommendation 1.

## What it brings back

A measured design and a budget for the maintainer's decision. On acceptance: the [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) amendment,
then a plan for step 2 with a task each, and a bug for each finding of cause 4 and for causes 2 and 3
where the plan does not hold them. Until then [bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md) stays open, and the adopter has the corrected
memo.

## Review, 2026-12-14

Reviewed by the architect and enforcement lenses (full reviews kept with the working files). Both hold
the direction: count work per call in CI, time it only at release, keep answers the engine computed,
stop resending what it holds. Neither lets the recommendation go to the maintainer as written. Sorted
into what changes the decision, what is a defect to fix now, and what is the plan's detail:

**Corrections to this record (measured or read again):**

- **The kernel does not send the whole environment per request.** `envOf`
  (`packages/core/src/native-seam.ts:643`) sends only the variables the engine reads (`ENV_READ`,
  finding 4545). The 4.1 kB is `isCI()` and `detectFormat()` passing the whole environment as their own
  argument (`packages/core/src/environment.ts:14`, `:26`), and D's floor measurement sent `process.env`
  by hand: its 14.5 to 14.9 µs is a request the kernel never makes. Sending the environment once per
  handle would break finding 5958 (`CI` may change between requests). Withdrawn from step 2.2.
- **The floor was measured on a declined request** (6.5 to 7.0 µs), which costs more than an answered
  one (B); it is not the floor.
- **C over A was chosen against the adopter's shape.** On it A's `identify` phase took 21/16/12 ms
  against 0.19.0's 30/21/21; C's index 138 to 165 ms. The gap the record could not explain decides the
  choice. Withdrawn: A against C is not decided.
- **Lazy A's rejection** rests on [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)
  clause 10 (how often a caller's function runs), not on its section on combined predicates.

**What changes the decision:**

1. **A new ADR that extends [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) and [ADR-027](../../adr/027-every-host-language-writes-every-dialect.md)**, not a clause inside [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md): its later changes have
   all been new ADRs (026, 027), and it must lift two of [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s lines explicitly (a facts cache is
   out of scope; a host holds no memo of its own), classing a kept engine answer, keyed by data, as
   seam plumbing.
2. **Kept answers are one kernel primitive** on `@nielspeter/eess/internal`, registered with the cache
   registry, its keys declared per function as data (the function's declared parameters) in the
   dialect's description; one runtime per host keeps them ([ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 2). Four dialects already
   keep answers, each its own way (`boxesOf`, eess-ts's file answers, eess-mermaid's classes); a fifth
   shape is refused, and converging the four is a later record.
3. **Only what the engine holds unchanged is kept,** and only what the engine vouches it read from that
   alone (fail-closed: an unvouched answer is never kept). An answer that read the disk or the
   environment, and any mutable input (a ts-morph node, a hand-built corpus, a receipt), is asked
   again. Each answer handed out is a copy no later caller shares.
4. **A batch that doubles** (1, 2, 4, …, as eess-ts already asks, finding 5705) in place of an index
   after N misses: a pass costs O(log n) requests, and a caller pays at most twice what it asked.
5. **The budget's form:** the first pass over distinct inputs as well as later passes (the adopter's
   case is a first touch); a ceiling per function recorded once that may only go down (a ratchet, as
   [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 7's known differences), not acceptance at every release; no floor that only an
   unbounded cache or a reimplementation can meet; a parity run whose committed result `check:release`
   requires, `manual` until it does.
6. **The counts are made in the engine, per handle,** where every request passes (a JavaScript counter
   misses `heldAsk` and eess-md's direct calls, and would not see the Python host), asserted exactly
   (1, never "at most 1", which a stand-in or a missing count meets), each with a non-vacuity row.
   Today's counters are per thread or per process (`resolve.rs`' `ANCHOR_SETS_BUILT`), which can read 0
   from the wrong thread.
7. **One encoder and one call door for the family,** in the kernel (`toPlan`, the family's
   `{op: 'call'}`), carrying the same filtered environment in every build: no second encoder held equal
   by a test, no branch only a mutants build takes. The statm file kept open is reopened after a fork.

**Defects against accepted decisions, to record as bugs now** (no design needed):

- eess-ts's node helpers send the node's whole file with every call (`nodeArg`,
  `packages/ts/src/native-call.ts:75`), against [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 6 ("each file is sent once per handle"):
  up to 237 times over.
- `isCI()` and `detectFormat()` send the whole environment as an argument: 80 to 129 µs a call.
- `getSourceFiles()` costs 160 to 206 ms on every call (0.16.0: 0.5 to 0.9 ms).
- `resolveLink`'s answer finds its document by a linear scan of the corpus
  (`packages/md/src/native-functions.ts:63`) beside a path index eess-md already keeps.
- `present_external_roots` resolves against the process's directory, not the request's.
- Cause 4: `collectMentions`, `formatViolations*`, eess-mermaid's reads of a held tree, a target's cold
  first resolution, a links select's cost.

**The plan's detail** (kept in the reviews for whoever writes the ADR and its plan): the non-vacuity row
for each mechanism; closing the called-surface list over methods (`getSourceFiles()`, `doc.root`,
`.test()`) and not exports alone; a liveness test for each function declared to read live; the edge
corpus (self-link, sibling, `?q`, empty URL, `tryExtensions`, `anchorRule`) for every kept-answer
path, in every host; Python's tables held on the corpus object, by identity.

**What remains to measure before A or C is chosen:** a time-boxed spike that explains the gap (A's
select-time resolution against C's index: cold against warm, and a 1.88 MB answer against 105 kB) on
the adopter's shape, first pass and later, on a quiet machine. The candidate to beat A is C's kept
answers with A's compact encoding and a fixed cold first resolution; the acceptance test is the
adopter's shape.

## Appendix: the amendment D drafted, for the decision

As drafted, not accepted; numbers from a loaded machine (Method).

### The drafted clause 18

> 18. **A function called outside a rule pays for what it reads, and costs no more than the release
>     before it.**
>     - **Which functions.** Every function a package exports that a caller may call outside a rule
>       and that answers a value (`resolveLink`, `createViolation`, `generateCodeFrame`,
>       `parseFeature`, a predicate's `test()`, a cut such as `cleanValue`) is on one list, the
>       package's _called surface_, generated from the entries the package records (`recordedEntry`,
>       `nativeCalled`) and checked against its exports, so a new export is on the list or is
>       declared rule-only by name. A builder, a rule's terminal, and a function a run calls once
>       (`corpus()`, `project()`, a report) are not on it, but are timed by the parity run below.
>     - **The work a call may do** (a structural budget; counted, never timed, so CI can gate it):
>       1. **One request at most.** A call makes at most one request to the library. A call whose
>          answer the host already holds for the same arguments and the same held data makes none.
>          A function asked of every element of a collection the engine holds (a document of a
>          corpus, a link, a node of a file) may answer its collection in one request and keep the
>          answers with it; then it makes one request per collection, not per element.
>       2. **No resend.** A request names what the engine already holds (a corpus, a document, a
>          file, a parsed tree) by reference, and carries no text, tree or environment the function
>          does not read. Its size does not grow with the size of a held file, a held corpus or the
>          process's environment.
>       3. **No redo.** Inside the engine, a call parses no text the handle already parsed, rebuilds
>          no index the handle keeps for a corpus or a project, and walks nothing the handle holds
>          but did not change ([bug 0699](../bugs/fixed/0699-an-eess-md-link-walks-every-parse-it-keeps-after-every-request.md), [bug 0700](../bugs/fixed/0700-the-native-resolver-builds-per-call-what-stock-built-once-per-corpus.md)). Each kind of work is a named counter on
>          the handle.
>       4. **Flat in what it does not read.** The counts of a call are the same at 10 and at 1,000
>          documents, and for a node in a 1 kB and a 100 kB file.
>     - **The time a call may take** (a parity budget; wall clock, outside CI). Per call, on a later
>       pass over the parity inputs, no function on the called surface costs more than twice what
>       the same call cost on the release before, or that release's cost plus 5 µs, whichever is
>       larger. Until a function meets that against the last TypeScript release of its package
>       (eess 0.12.0, eess-md 0.19.0, eess-ts 0.16.0, eess-mermaid 0.10.0, eess-gherkin 0.9.0,
>       eess-crossvalidate 0.14.0), it is held to that release as well. A run of the parity inputs
>       peaks at no more than 1.25 times the previous release's resident memory. A release ships
>       only when the parity run is within budget, or when its changeset names each function over
>       budget, by how much, and the owner's acceptance, as clause 10's refusals are accepted.
>     - **A budget never decides a verdict.** It gates eess's own build and release, never an
>       adopter's run: no call is cut short, timed out or answered differently because it is slow
>       ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)). A faster
>       path answers exactly what the one request per call answers, proven over the recorded cases
>       and over this repository's corpus and source, compared whole.
>     - **Why counts in CI and time at release.** Wall-clock time on a shared runner flakes, and a
>       gate that flakes is read as noise ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 1);
>       counts are exact and fail on the change that adds the work. Counts cannot see a request that
>       got slower, so the parity run times what counts cannot, against the release an adopter
>       would compare with ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)
>       rule 5: a bound is set from measurement, and changing it re-measures).
>     - **The floor.** 5 µs is below what one request costs through the seam today (a request the
>       engine declines at once, 6.5 to 7.0 µs; with the `cwd` and environment the kernel sends,
>       14.5 to 14.9 µs; this spike). A function whose stock cost is a few microseconds therefore
>       meets the budget only by an answer the host already holds (rule 1) or by a call path cheaper
>       than a judgement; that is intended. The floor is the owner's number to move, by
>       re-measuring ([ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) rule 5).

### Its drafted Enforcement rows

| Clause                                                                                             | Tier | Mechanism                                                                                                                                                                                                                                                                                           | Status  |
| -------------------------------------------------------------------------------------------------- | ---- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------- |
| **18** — the called surface is one list, checked against the exports                               | 1    | a surface check beside `check:surface` (`scripts/check-called-surface.mjs`): every function export of each root and subpath is on the package's list (`packages/<pkg>/called-surface.json`) or declared rule-only; not written                                                                      | pending |
| **18** — at most one request per call, none for a held answer                                      | 2    | `packages/<pkg>/tests/called-surface/requests-per-call.test.ts`: drives each listed function through the package entry over a fixture, reads the seam's request counter (`nativeRequestCounts()` on `@nielspeter/eess/internal`), asserts ≤ 1 a call on a first pass and 0 on a repeat; not written | pending |
| **18** — no resend: request size flat in held file, corpus and environment                         | 2    | the same tests, at two fixture sizes (10/1,000 documents; 1 kB/100 kB file) and with a 64 kB environment variable set: bytes a call equal across the sizes; not written                                                                                                                             | pending |
| **18** — no redo: no parse, index build or walk of held data                                       | 2    | engine counters per handle (`parses`, `indexes_built`, `walks`, after `resolve::anchor_sets_built` and `bounded::Arrivals::walks`), read by `native/crates/eess-seam/tests/seam/called_surface.rs` from the host's captured requests replayed into the seam's `Engine`; run by `native-test`        | pending |
| **18** — flat in what it does not read                                                             | 2    | the two-size rows above                                                                                                                                                                                                                                                                             | pending |
| **18** — the parity budget, time and memory, against the previous and the last TypeScript release  | 3    | `scripts/parity-run.mjs`, RELEASING.md step 3d (outside CI, before the tag), three runs, ranges, prints the table and exits non-zero over budget; not written                                                                                                                                       | pending |
| **18** — a budget never decides a verdict; a faster path answers what one request per call answers | 2    | the recorded cases replayed through the faster path (`host-replays`), plus a whole-answer differential over this repository's links and source, as [bug 0698](../bugs/fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)'s Verification asks                | pending |
