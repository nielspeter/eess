# Bug 0672: vitest collects two fixture files as tests

## Status

- **State:** Draft — reproduced 2026-11-28 at 8595143c (Node 24.22.0) with `npx vitest list` in
  each package; no red test yet.
- **Severity:** Low — no false green: both files hold one empty `it` that passes, so each suite
  reports one file and one test more than it has. The cost is to the fixtures: while they are
  collected, each must stay a passing vitest file. A fixture that needs a failing `it`, or none at
  all, reds its package's suite, the same trap [plan 0237](../plans/completed/0237-eess-runtime-use-only-in-rule-files.md)
  met in `packages/ts` ("No test suite found in file").
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

`packages/md` and `packages/crossvalidate` collect a fixture as a test file of their own suite:

```text
$ cd packages/md && npx vitest list --filesOnly | grep -n fixtures
78:tests/fixtures/corpus/src/example.test.ts
$ npx vitest list | grep fixtures
tests/fixtures/corpus/src/example.test.ts > does a thing

$ cd packages/crossvalidate && npx vitest list --filesOnly | grep -n fixtures
14:tests/fixtures/citations/tests/example.test.ts
$ npx vitest list | grep fixtures
tests/fixtures/citations/tests/example.test.ts > exists
```

So one of md's 78 collected files and one of crossvalidate's 14 is a fixture. Each runs and passes
(`npx vitest run tests/fixtures/…/example.test.ts`: `Test Files 1 passed (1)`, `Tests 1 passed (1)`).
The same command in `packages/core`, `ts`, `mermaid` and `gherkin` lists no file under `fixtures/`.

## Reproduction

In a worktree of 8595143c after `npm ci && npm run build`, run `npx vitest list --filesOnly` and
`npx vitest list` in `packages/md` and `packages/crossvalidate` and grep for `fixtures`. Each listing
takes a few seconds. Output above.

## Root cause

Both packages' configs collect `include: ['tests/**/*.test.ts']` and exclude nothing
(`packages/md/vitest.config.ts`, `packages/crossvalidate/vitest.config.ts`), and both files sit
under `tests/` with a `.test.ts` name:

- `packages/md/tests/fixtures/corpus/src/example.test.ts` is the file the fixture ADR
  `packages/md/tests/fixtures/corpus/docs/adr/0001-good.md:7` cites, `` `src/example.test.ts` `` →
  `it('does a thing')`, for `adrEnforcement`'s cited-path check. [Plan 0455](../plans/completed/0455-a-corpus-built-from-text.md)
  already counts it as "a 23rd `.test.ts` … a fixture".
- `packages/crossvalidate/tests/fixtures/citations/tests/example.test.ts` holds `it('exists')`, the
  title `packages/crossvalidate/tests/fixtures/citations/docs/adr/0001-good.md:7` cites. The fixture
  project's `tsconfig.json` includes `tests`.

`packages/ts/vitest.config.ts` excludes `tests/fixtures/**` and says why: fixtures "are INPUTS to
rules, never suites" (its own comment; the line came with
[plan 0237](../plans/completed/0237-eess-runtime-use-only-in-rule-files.md)).
The other two configs were never given that line.

## Fix

Not designed. The obvious candidate is `packages/ts`'s line: add `'tests/fixtures/**'` to each
config's `exclude`, next to vitest's defaults. Renaming the files is the other candidate, but they
are named as test files on purpose: they stand for the files an ADR cites.

## Verification

- [ ] Red first: a check that `npx vitest list --filesOnly` in `packages/md` and
      `packages/crossvalidate` names no path under `tests/fixtures/`. Today it names one in each.
- [ ] Each package's collected-file count drops by exactly one (at 8595143c md 78 → 77,
      crossvalidate 14 → 13),
      and the suites that read the fixtures (`packages/md/tests/adr.test.ts`,
      `packages/crossvalidate/tests/md-ts.test.ts`) stay green.
- [ ] `npm run validate` green.

Deferred: none
