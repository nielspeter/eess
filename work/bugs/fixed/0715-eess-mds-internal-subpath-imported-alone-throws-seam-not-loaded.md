# Bug 0715: eess-md's internal subpath imported alone throws "seam not loaded"

## Status

- **State:** Fixed — 2026-12-14, on `fix/0715-internal-loads-the-seam`: `internal.ts` loads the engine's call,
  and every entry of the `exports` map is tested imported alone.
- **Severity:** Medium — the calls throw, so nothing passes falsely; a caller that imports only
  `@nielspeter/eess-md/internal` cannot use its functions, and the architecture rule's own advice points
  there (`arch.rules.ts:444`: "call tagIsLanguage(block.lang, language) from @nielspeter/eess-md/internal").
- **Origin:** self-found · review of [bug 0711](./0711-rules-ledgers-findstate-fails-when-the-subpath-is-imported-alone.md) (2026-12-14); the same defect on another path.
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

In a fresh Node process that imports only `@nielspeter/eess-md/internal`, `tagIsLanguage`, `proseText`
and `unclosedFences` each throw `eess-md: <name>() was called before eess-md's seam loaded`. This
repository's scripts (`scripts/lib/proposal-ruling.mjs:36`) work only because they import the root too.

## Root cause

As [bug 0711](./0711-rules-ledgers-findstate-fails-when-the-subpath-is-imported-alone.md): the functions are answered through the engine call `native-collect.ts` registers
when it loads, and only the package root loads it; `packages/md/src/internal.ts` does not.

## Fix

`internal.ts` loads `native-collect.ts` (it is not under `rules/*`, so the arch rule
`md/rules-import-only-the-root` does not apply). The test drives every entry of the package's `exports`
map, each in a fresh process calling one function the engine answers, so a new subpath cannot ship the
same defect untested.

## Verification

- [x] Red first, in a fresh Node process per entry of the package's `exports` map:
      `packages/md/tests/rules-subpath-alone.test.ts`, the describe
      `each entry of the package imported alone (bug 0715)`; `./internal` answered `tagIsLanguage`,
      `unclosedFences` and `proseText` only after the fix (red before it). `./rules/adr`'s one export
      takes a corpus, which only the root makes, so that entry is asked only to load.
- [x] The root's row asks a function the engine answers (`cleanValue`): red, with the ledger's rows,
      when the root no longer loads the engine's call (testing review).
- [x] A new entry cannot ship untested: `it('names every entry of the exports map')` (red with an
      entry added to the map).
- [x] `check:arch` green: `internal.ts` is not under `rules/*`.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's merging head.

Deferred: none
