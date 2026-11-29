# Bug 0675: the frozen-scope rule id names no finding

## Status

- **State:** Draft — read from the source 2026-11-29 on `main` at 8595143c; no red test yet.
- **Severity:** Low — no false green. When a `frozen` glob names no terminal folder, `check:corpus`
  refuses to start: it prints `frozenScopeRefusal`'s text and exits 1 (`scripts/check-corpus.mjs:261-263`).
  But that refusal carries no rule id, so `--format json` emits no finding for it, and the exported
  id `corpus/frozen-scope` (`scripts/lib/frozen-scope.mjs:45`, `FROZEN_SCOPE_RULE`) is imported by
  nothing and carried by no finding.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-29.
- **Reported:** 2026-11-29

## Symptom

`scripts/lib/frozen-scope.mjs:45` exports `FROZEN_SCOPE_RULE = 'corpus/frozen-scope'`. Nothing in
`scripts/` or `packages/` imports it: a search for `FROZEN_SCOPE_RULE` finds its definition only. The
refusal it names is a sentence on stderr and an exit 1, not a finding, so a reader of the JSON stream
gets no record of why the gate stopped. The `corpus/frozen-scope` row in `scripts/check-nonvacuity.mjs`
asserts on the sentence's text (`does not name a terminal folder`), not on an id; the row's name is the
only other place the id appears.

## Reproduction

```sh
grep -rn "FROZEN_SCOPE_RULE" scripts packages --include=*.mjs --include=*.ts
```

prints only `scripts/lib/frozen-scope.mjs:45`. With a `frozen` glob of `work/**`, `node
scripts/check-corpus.mjs --format json` exits 1 with an empty stdout and the sentence on stderr.

## Root cause

The refusal was built as an early exit before any finding exists, beside the other two refusals at
the gate's start (`scripts/check-corpus.mjs:172`, `:315`); the id was exported for a finding that
was never written.

## Fix

Not designed. Either the refusal becomes a finding with the id, so the JSON stream carries it and a
row can assert it by id, or the unused export goes. The other two start-up refusals have the same
shape and no id either.

## Verification

- [ ] Red first: with a `frozen` glob of `work/**`, `--format json` carries a finding with ruleId
      `corpus/frozen-scope`, and the `corpus/frozen-scope` row asserts it by id. It carries none today.
- [ ] Or, if the refusal stays a refusal: `FROZEN_SCOPE_RULE` is removed, and nothing else changes.
- [ ] `npm run validate` green.

Deferred: none
