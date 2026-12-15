# Bug 0699: an eess-md link walks every parse it keeps after every request

## Status

- **State:** Fixed — 2026-12-14, on the branch `bugs/eess-1.0-adopter-findings`: a link walks what it
  keeps only when a parse arrived since its last walk, or when that walk left it over its bound.
- **Severity:** Medium — the answers are right, but every eess-md request paid for every parse the link
  holds, in every corpus: a call that needs one link and one target cost more the more was held.
- **Origin:** self-found · measuring [bug 0698](../fixed/0698-each-eess-md-function-called-outside-a-rule-pays-a-round-trip-to-the-engine.md)
  (2026-12-14), the slowdown an adopter reported on upgrading to 1.0.0.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

`resolveLink`'s cost per call depended on what else the engine held. Measured on this repository's
Markdown (733 files, 9,640 links), Linux, Node 24.22.0, the worktree's build:

| `resolveLink`, µs a call                          | before | after |
| ------------------------------------------------- | ------ | ----- |
| the corpus alone                                  | 87     | 43    |
| with one unrelated 3,000-document corpus held too | 331    | 47    |
| with two held                                     | 341    | —     |

In the engine alone (the host's captured requests replayed into the seam's `Engine`, no Node), a
`cleanValue` call, which reads no corpus, cost about 50 µs before and 8 µs after.

## Reproduction

Through the link as the seam drives it: hand over a corpus, trim, then answer calls that read no text
and trim after each, as the seam does (`native/crates/eess-seam/src/md.rs:82`); before the fix the link
walked everything it keeps after each call. The test is
`cmd::serve::tests::a_call_that_reads_no_text_is_not_followed_by_a_walk_of_what_the_link_keeps` in
`native/crates/eess-md-native/src/cmd/serve.rs`: four walks where one belongs, before the fix.

## Root cause

After every eess-md request but `read`, `release` and `parses`, the seam trims the link to its bound
(`native/crates/eess-seam/src/md.rs:82`), and `Arrivals::trim` (`native/crates/eess-kernel-native/src/bounded.rs`)
rebuilt a set of every key the link keeps, scanned every key for arrivals and summed every entry's
weight: work in proportion to every parse held, whatever the request read. A `judge` of `kind: "call"`
(each eess-md function called outside a rule) reads no new text, so the walk found nothing to do, every
time.

eess-ts's and eess-crossvalidate's handles trim per request too (`eess-ts-native/src/serve.rs`,
`eess-ts-native/src/check.rs`, `eess-crossvalidate-native/src/ts.rs`), but over maps of projects with a
weight of one each, a handful of entries: checked, and not this defect.

## Fix

`Arrivals::trim_grown` (`native/crates/eess-kernel-native/src/bounded.rs:65`), for a map its owner only
grows between calls: with no entry inserted since the last walk, and that walk leaving the map within
its bound, a walk would remove nothing, so none is made; otherwise it is `trim`. `Arrivals` keeps the
weight its last walk left (`bounded.rs:56`) and counts its walks (`walks()`, `bounded.rs:23`). The link
trims with it (`native/crates/eess-md-native/src/cmd/serve.rs:193`): its kept parses are only inserted
between trims (a parse keyed by its text's hash; nothing but the trim removes one, checked), so the
bound is kept exactly as before: an entry the last request brought in still stays, and a link over its
bound is still walked at the next trim.

## Verification

- [x] Red first, through the link: `a_call_that_reads_no_text_is_not_followed_by_a_walk_of_what_the_link_keeps`
      walked four times where one belongs; green after the fix. After a review it goes on: a new text
      arrives and is walked, what came before goes, and the arrival, over the bound alone, goes at the
      next trim. Sabotaged by hand: an emptied `Link::trim` and a `Link::trim` that walks every time are
      each red.
- [x] The kernel's own tests (`native/crates/eess-kernel-native/src/bounded.rs`):
      `a_grown_map_is_walked_only_when_it_changed_or_is_over_its_bound` (no walk when nothing arrived
      within the bound, a walk on an arrival or a lowered bound);
      `a_map_left_over_its_bound_by_its_arrivals_is_walked_again` (an arrival kept over the bound goes at
      the next trim, though nothing arrives); `a_grown_map_is_trimmed_as_trim_trims_it` (over one
      sequence of arrivals and bounds, the map and the count removed equal `trim`'s at every step, with
      fewer walks).
- [x] The suites of `eess-kernel-native`, `eess-md-native`, `eess-seam`, `eess-ts-native` and
      `eess-crossvalidate-native` pass but for their tests that need stock eess (`native/eess-stock`,
      absent on the machine), which fail the same way on `main` at a99a07e7, checked in a worktree of it.
- [x] The time per call measured before and after (the table above).

The invariant the skip relies on, that the link's kept parses are only inserted between trims, holds at
every site that writes them today (checked by the review) and is stated in `Link::trim`'s comment; a
type that allows nothing else is [bug 0701](../fixed/0701-the-links-kept-parses-are-insert-only-by-comment-not-by-type.md).

Deferred: none
