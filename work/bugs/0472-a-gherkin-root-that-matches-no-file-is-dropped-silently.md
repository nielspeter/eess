# Bug 0472: a gherkin root that matches no file is dropped silently

## Status

- **State:** Draft — recorded 2026-10-18 from PR #236's review (architect). Read from the source; no red test yet.
- **Severity:** Medium — a silent pass: one mistyped root of several removes its feature files from every rule.
- **Origin:** self-found · PR #236's review, 2026-10-18.
- **Reported:** 2026-10-18

## Symptom

At the native cutover the loader is eess-gherkin-native (`crates/eess-gherkin-native/src/load.rs`
`features`, about lines 206-216), which matches all roots over one walk as stock 8595143's load.ts
(lines 121-130) did; eess-md-native's dead-root refusal (`crates/eess-md-native/src/corpus_load.rs`)
is the one to share, not a TS helper in `@nielspeter/eess/internal`.

eess-gherkin's loader (`packages/gherkin/src/load.ts` lines 121-130 at 8595143) matches all roots at once with
`picomatch([...options.roots])` over one walk, as eess-md's `corpus()` did before [bug 0465](./fixed/0465-a-corpus-root-that-matches-no-file-is-dropped-silently.md). A mistyped
root beside a live one contributes nothing, and nothing says so.

## Fix

Move the check into the kernel, beside `walkFiles` in `@nielspeter/eess/internal`
(`packages/core/src/internal.ts`): "which of these root globs matches no walked, non-ignored file".
Then have eess-md's `corpus()` ([bug 0465](./fixed/0465-a-corpus-root-that-matches-no-file-is-dropped-silently.md)) and eess-gherkin's loader call it, with the refusal message
and the "only when another root loads" rule moving with it. [Plan 0455](../plans/completed/0455-a-corpus-built-from-text.md)'s text corpus would be the third
caller. The helper should also treat a negated root (`'!drafts/**'`), which never matches a file, as
not a dead root (PR #236's review).

## Verification

- [ ] Red first: a two-root gherkin load with one mistyped root loads with no finding
- [ ] Green: it is refused, naming the root, through the shared kernel helper

Deferred: none
