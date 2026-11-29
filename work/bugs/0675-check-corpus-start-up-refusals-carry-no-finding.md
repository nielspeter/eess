# Bug 0675: `check-corpus.mjs`'s start-up refusals carry no finding

## Status

- **State:** Draft — read from the source and measured 2026-11-29 on `main` at 8595143c; reviewed the
  same day by the method lens (below); no red test yet.
- **Severity:** Low — no false green. Each refusal stops the gate with exit 1. But it writes only a
  sentence to stderr, so the machine-readable stream carries nothing: `--format json` exits 1 with an
  empty stdout, and a reader of that stream learns that the gate failed but not why. One of the three
  even has an id exported for it that no finding carries.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-29.
- **Reported:** 2026-11-29

## Symptom

`scripts/check-corpus.mjs` refuses to start in three cases, each a `console.error` and `return 1`
before any finding exists:

- a root in `ROOTS` that is classified as neither site nor repo-native (`scripts/check-corpus.mjs:176-184`);
- a `frozen` glob that names no terminal folder (`:261-265`), using `frozenScopeRefusal`'s sentence;
- `SITE_OPTS.resolveDirectories` set to true (`:317-325`).

None of them carries a rule id. For the second, `scripts/lib/frozen-scope.mjs:45` exports
`FROZEN_SCOPE_RULE = 'corpus/frozen-scope'`, which nothing imports. `git log -S FROZEN_SCOPE_RULE`
shows one commit, `00b77201` (#101), which added it and never used it. The `corpus/frozen-scope` row in
`scripts/check-nonvacuity.mjs` asserts on the sentence (`does not name a terminal folder`), not on an
id. The id appears there only as that row's name, in the row list (`scripts/check-nonvacuity.mjs:6483`)
and in a comment (`:3031`).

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

Not designed. Each refusal becomes a finding with its own rule id, carried in the JSON stream and
asserted by its row by id (`corpus/frozen-scope` for the second), or the refusals stay stderr-only by
decision and the unused export goes. Either way all three get the same answer.

## Verification

- [ ] Red first: with a `frozen` glob of `work/**`, `--format json` carries a finding with ruleId
      `corpus/frozen-scope`, and the `corpus/frozen-scope` row asserts it by id. It carries none today.
- [ ] The same for the other two refusals, each with its own id and a row asserting it.
- [ ] Or, if the refusals stay stderr-only: that is stated in `scripts/check-corpus.mjs` beside them,
      and `FROZEN_SCOPE_RULE` is removed.
- [ ] `npm run validate` green.

Deferred: none

## Review, 2026-11-29

The method lens reviewed the first form of this record, which named only the frozen-scope id. Its
two fix options fixed different things, and the other two refusals, which share the cause, had no home;
the record now covers all three. Three pointers landed on the wrong lines, and the reproduction could
not be repeated as written; both are corrected.
