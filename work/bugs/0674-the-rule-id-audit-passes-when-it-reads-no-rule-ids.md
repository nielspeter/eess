# Bug 0674: the rule-id audit passes when it reads no rule ids

## Status

- **State:** Draft — reproduced 2026-11-28 at 8595143c (Node 24.22.0), after
  [plan 0662](../plans/completed/0662-the-corpus-rows-run-in-one-process.md); no red test yet. Half
  of this is a design question: where the audit learns which ids the gate can emit. That is the
  question [bug 0628](./0628-the-nonvacuity-rule-id-audit-reads-only-corpus-ids.md) leaves open for
  the rule files, so the two should be designed together. The other half, an OK over zero ids, is a
  plain defect with an obvious fix.
- **Severity:** Medium — no false green today: the audit reads 38 ids from `scripts/check-corpus.mjs`.
  But it is a non-vacuity instrument that reports a pass built from nothing
  ([ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md)), and losing **some** ids is as
  silent as losing all: moving one id into an import or a template string makes it read 37, its own
  extractor check (which counts only the 15 `ruleId:` sites, not the 15 `.rule({ id: … })` ones) still
  passes, and it prints `OK · all 37`. A zero floor would not catch that. Moving the literals into
  constants in another module takes it to 0; a constants table in the same file is still read (38).
  The wrapper gate below goes green only under `QA_ONLY`: in a full run every corpus row would red.
  Measured by the enforcement and method reviews.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

`check:nonvacuity`'s rule-id coverage audit (`scripts/check-nonvacuity.mjs:7152-7197`) checks that
every rule id `check-corpus.mjs` can emit has a fixture asserting it. When the gate's source has no
`'corpus/…'` literal in it, the audit reads zero emittable ids and prints OK:

```text
$ QA_ONLY='gate coverage' node scripts/check-nonvacuity.mjs        # real check-corpus.mjs
nonvacuity: rule-id coverage — FAILED · check-corpus.mjs can emit 38 rule id(s) no fixture asserts on: corpus/accepted-proposal-denominator-empty, …
exit 1

$ QA_ONLY='gate coverage' node scripts/check-nonvacuity.mjs        # check-corpus.mjs replaced by a 5-line wrapper
nonvacuity: rule-id coverage — OK · all 0 rule ids check-corpus.mjs can emit are asserted by a fixture
exit 0
```

The first run fails as it should, because a one-row `QA_ONLY` run asserts no corpus ids (noted in
[plan 0662](../plans/completed/0662-the-corpus-rows-run-in-one-process.md)). The second run asserts
the same nothing, against a gate whose ids the audit cannot see, and passes. The run exits 0.

The audit's own reading, applied to the gate with each `'corpus/x'` literal rewritten as
`IDS['x']` (41 replacements, nothing else changed):

```text
scripts/check-corpus.mjs: emitted 38 · ruleId: literals 15 · parsed 15 → FAILED (38 unfixtured)
check-corpus.constants.mjs: emitted 0 · ruleId: literals 0 · parsed 0 → OK · all 0 rule ids
```

## Reproduction

In a worktree of 8595143c after `npm ci && npm run build` (7 s and 11 s here). Each harness run
below took under a second.

1. `QA_ONLY='gate coverage' node scripts/check-nonvacuity.mjs` and grep `rule-id coverage`: FAILED,
   38 ids, exit 1.
2. Replace `scripts/check-corpus.mjs` with a wrapper that delegates to a binary:

   ```js
   #!/usr/bin/env node
   import { spawnSync } from 'node:child_process'
   const r = spawnSync('eess-native', ['corpus', ...process.argv.slice(2)], { stdio: 'inherit' })
   process.exit(r.status ?? 2)
   ```

   Run step 1 again: `OK · all 0 rule ids`, exit 0. Restore the file with
   `git checkout -- scripts/check-corpus.mjs`.

3. Copy `scripts/check-nonvacuity.mjs:7162-7177` verbatim into a script that takes the source path
   as its argument, with an empty asserted set. Run it over the real gate and over
   `sed -E "s/'corpus\/([a-z0-9-]+)'/IDS['\1']/g" scripts/check-corpus.mjs`. Output above.

## Root cause

The ids the gate can emit are read from its source text with a regex,
`/'(corpus\/[a-z0-9-]+)'/g` over `readFileSync('scripts/check-corpus.mjs')`
(`scripts/check-nonvacuity.mjs:7162-7165`). The audit fails in two cases: the extractor parsed
fewer `ruleId: '` assignments than it counted (`:7173-7176`, `:7179`), or an emitted id is not
asserted (`:7177`, `:7186`). In any other case it prints OK (`:7192-7197`). Nothing requires the
emitted set to be non-empty. The extractor guard counts its denominator in the same text, so when
the text carries no literals both counts are 0 and the guard passes too. Any change that takes the
ids out of quoted literals in that one file leaves the audit with nothing to read: a constant, an
import from `scripts/lib/`, a template string, or a gate that is not JavaScript. It reads 0 and says
OK.

The comment above the audit states the design: "Emitted ids are read from the SOURCE; asserted ids
from the RUN. The two halves must come from different places or the audit proves nothing"
(`:7160-7161`). That rationale holds. The gap is the missing floor, plus a source reader that only
understands one way of writing the gate.

## Fix

Not designed. Candidates:

- The floor, which is obvious and needed whatever else is chosen: refuse when `emittedRuleIds.size`
  is 0, as [ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md) asks of every pass.
- The design question, shared with [bug 0628](./0628-the-nonvacuity-rule-id-audit-reads-only-corpus-ids.md):
  where the emittable ids come from. One option is the gate's source, as now. Another is a list the
  gate declares and exports, but then the audit reads a claim, not the code. A third is the gate
  listing its ids when it runs (`--list-rule-ids`), which a gate in any language can answer and
  which keeps the two halves in different places.

## Verification

- [ ] Red first: the audit's reading over a gate source with no `'corpus/…'` literal prints
      `rule-id coverage — OK · all 0 rule ids` and exits 0 today. It must fail and name the empty
      denominator.
- [ ] The constants rewrite above, with the constants in another module, fails the audit rather than
      reading 0.
- [ ] Red first, the partial loss: one id moved into an import makes the audit fail and name the id
      it can no longer see, rather than print `OK · all 37`.
- [ ] Over the real `scripts/check-corpus.mjs`, the merged run still reports
      `OK · all 38 rule ids` (or the count of the day).
- [ ] `npm run validate` green.

Deferred: where the emittable ids should come from, the design half, → [bug 0628](./0628-the-nonvacuity-rule-id-audit-reads-only-corpus-ids.md), designed with it.
