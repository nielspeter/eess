# Bug 0478: a corpus root with files but no Markdown contributes nothing, and nothing says so

## Status

- **State:** Fixed — 2026-12-09, in the native release (finding 6089): `corpus()` and
  `corpusFromText()` refuse a root that matches files but no Markdown document beside a root that
  loads, as [bug 0465](./0465-a-corpus-root-that-matches-no-file-is-dropped-silently.md) refuses one that matches no file; `expectEmptyRoots` ([bug 0475](./0475-a-corpus-root-cannot-be-declared-empty-and-a-non-markdown-root-is-silent.md)) is
  the one way to keep one. Recorded 2026-10-18 from PR #237's review (method, architect).
- **Severity:** Low — a silent pass on a rare shape: a Markdown root mistyped so that it matches only
  other files. Code-glob roots contribute nothing on purpose.
- **Origin:** self-found · PR #237's review, 2026-10-18.
- **Reported:** 2026-10-18

## Symptom

`corpus({ roots: ['docs/**', 'adr/*.txt'] })` loads `docs/` and nothing from the second root, and
nothing says so. [Bug 0465](./0465-a-corpus-root-that-matches-no-file-is-dropped-silently.md) refuses a root that matches no file; this one matches files, so it is not
refused. [Bug 0475](./0475-a-corpus-root-cannot-be-declared-empty-and-a-non-markdown-root-is-silent.md) made it declarable (`expectEmptyRoots`), but nothing prompts its author to declare
it. Refusing it outright broke existing callers: measured on 2026-10-18, five tests in this
repository's own eess-md suite list code globs as roots beside their documents (`src/**/*.ts` in
`packages/md/tests/adr-citations-check-paths-not-titles.test.ts`, `pkg-*/**` in
`packages/md/tests/builders/external-root-pointers.test.ts`). How common it is in adopters is not
measured.

## Fix

Not designed. One candidate: refuse a root that matches only non-Markdown files unless it is
declared, with a migration line for callers that list code globs. Measure the three
adopters' root lists first, as [bug 0475](./0475-a-corpus-root-cannot-be-declared-empty-and-a-non-markdown-root-is-silent.md)'s spike did.

## Resolution

The owner's decision (2026-12-09, finding 6076): extend 0465's refusal to a root that matches no
Markdown, with `expectEmptyRoots` as the only way to keep one. No new mechanism: the dead-root check
names such a root `'<glob>' matches files but no Markdown document`, beside a root that loads, and a
corpus whose every root loads nothing is still not refused ([plan 0456](../../plans/completed/0456-kernel-notexist-and-dead-glob.md) owns that). Measured on the three
adopters before it was built (finding 6089): this repository's gates are unchanged; its own suite's
three test files that list code globs as roots (`src/**/*.ts`, `pkg-*/**`) declare them, and
`corpus-dead-root.test.ts`'s row now expects the refusal.

## Verification

- [x] A design decided, against the adopters' root lists — the owner's decision of 2026-12-09, the
      adopters measured in finding 6089.
- [x] Red first, then green — `corpus-dead-root.test.ts`'s row ("refused unless declared") was red on
      8595143, which loaded the corpus; the native loader's own test and the recorded case it now
      answers differently are listed in finding 6089.

Deferred: none
