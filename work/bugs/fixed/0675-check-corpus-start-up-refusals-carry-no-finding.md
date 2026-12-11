# Bug 0675: `check-corpus.mjs`'s start-up refusals carry no finding

## Status

- **State:** Fixed — 2026-12-09, in the native release: each of the three refusals is a finding under
  its own rule id, reported with `--format json|github` as the gate reports its other findings (exit 1,
  the JSON on stdout), and on the terminal the id comes before the refusal's text. An over-broad
  `frozen` glob is `corpus/frozen-scope` (`frozenScopeViolation` in `scripts/lib/frozen-scope.mjs`,
  the native-engine work's finding 0801); a root in `ROOTS` classified as neither site nor
  repo-native is `corpus/unclassified-root`, and a site profile that resolves directories is
  `corpus/site-resolves-directories` (`refused` and `startUpFinding` in `scripts/check-corpus.mjs`,
  finding 6117). Each has a non-vacuity row that asserts its id. Read from the source and measured
  2026-11-29 on `main` at 8595143c; reviewed the same day by the method lens (below).
- **Severity:** Low — no false green. Each refusal stops the gate with exit 1. But it writes only a
  sentence to stderr, so the machine-readable stream carries nothing: `--format json` exits 1 with an
  empty stdout, and a reader of that stream learns that the gate failed but not why. One of the three
  even has an id exported for it that no finding carries.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-29.
- **Reported:** 2026-11-29

## Symptom

`scripts/check-corpus.mjs` refuses to start in three cases, each a `console.error` and `return 1`
before any finding exists:

- a root in `ROOTS` that is classified as neither site nor repo-native (`scripts/check-corpus.mjs` lines 176-184 at 8595143);
- a `frozen` glob that names no terminal folder (`scripts/check-corpus.mjs` lines 261-265 at 8595143), using `frozenScopeRefusal`'s sentence;
- `SITE_OPTS.resolveDirectories` set to true (`scripts/check-corpus.mjs` lines 317-325 at 8595143).

None of them carries a rule id. For the second, `scripts/lib/frozen-scope.mjs:45` exports
`FROZEN_SCOPE_RULE = 'corpus/frozen-scope'`, which nothing imports. `git log -S FROZEN_SCOPE_RULE`
shows one commit, `00b77201` (#101), which added it and never used it. The `corpus/frozen-scope` row in
`scripts/check-nonvacuity.mjs` asserts on the sentence (`does not name a terminal folder`), not on an
id. The id appears there only as that row's name, in the row list (`scripts/check-nonvacuity.mjs`
line 6483 at 8595143) and in a comment (line 3031 at 8595143).

## Reproduction

In a copy of `scripts/check-corpus.mjs` beside it, with `'work/**',` appended as the first entry of
its `const FROZEN = [` list (as the `corpus/frozen-scope` row does):

```sh
node scripts/<the copy> --format json > out.json; echo "exit $?"; wc -c < out.json
```

prints `exit 1` and `0`; the sentence goes to stderr only. And

```sh
grep -rn "FROZEN_SCOPE_RULE" scripts packages --include=*.mjs --include=*.ts
```

prints only `scripts/lib/frozen-scope.mjs:45`.

## Root cause

The refusals were built as early exits, before the receipt exists, so there is nothing to put a
finding into; the frozen-scope id was exported for a finding that was never written.

## Fix

Each refusal is a finding with its own rule id, carried in the JSON stream and asserted by its row by
id: the first option, the same answer for all three. `refused(argv, finding, examined)` in
`scripts/check-corpus.mjs` reports one refusal's finding before any receipt exists, for each of the
three; the two new ids are quoted in the script, so the non-vacuity gate's rule-id coverage asks a
row for each.

## Verification

- [x] Red first: with a `frozen` glob of `work/**`, `--format json` carries a finding with ruleId
      `corpus/frozen-scope`, and the `corpus/frozen-scope` row asserts it by id. It carries none today.
      _Done:_ `scripts/lib/frozen-scope.test.mjs` and the row (the native-engine work's finding 0801).
- [x] The same for the other two refusals, each with its own id and a row asserting it. _Done:_ the
      rows `corpus/unclassified-root` and `corpus/site-resolves-directories` (`gateCorpusStartUpRefusal`
      in `scripts/check-nonvacuity.mjs`), each on a copy of the gate with one const changed: the finding
      by id, file and element on the parsed `--format json` report, and the id before the text on the
      terminal. Both FAILED on the gate before the change and pass after it.
- [x] Or, if the refusals stay stderr-only: that is stated in `scripts/check-corpus.mjs` beside them,
      and `FROZEN_SCOPE_RULE` is removed. _Dropped on purpose:_ the refusals are findings (the box above).
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check`
      exit 0 on the native release's tree.

Deferred: none

## Review, 2026-11-29

The method lens reviewed the first form of this record, which named only the frozen-scope id. Its
two fix options fixed different things, and the other two refusals, which share the cause, had no home;
the record now covers all three. Three pointers landed on the wrong lines, and the reproduction could
not be repeated as written; both are corrected.
