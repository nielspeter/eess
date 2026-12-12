# Bug 0233: an exclusion that suppresses every violation a rule produced is silent, and the rule reports green with a full denominator

## Status

- **State:** Fixed — 2026-12-09. In the native release (finding 6092 of eess-native, the owner's
  decision of 2026-12-09): eess-kernel-native's `exclude` (`crates/eess-kernel-native/src/filters.rs`)
  counts the violations a rule produced that are not configuration findings, and when its
  `.excluding()` leaves none of them and nothing else, adds an unsuppressable configuration finding
  naming the count and the declaration; `.expectAllExcluded()`, new on every `TerminalBuilder`, is
  the declaration, as `.expectEmpty()` is for an empty selection. `silent()` does not quiet it
  (decided: it quiets the zero-match advice only). Measured on the three users before it was built:
  only allow-list rules fire it (eess 4, the first adopter about 20 rule ids, the second adopter 2), each fixed by
  the declaration; eess's four are declared in `arch.rules.ts` and `arch.internal.rules.ts`.
- **Severity:** High — **false green.** A rule with a catch-all exclusion cannot
  fail, and nothing says so: no violation, no configuration finding, and an
  `examined` count that still reports a full denominator. [ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 1 is "a
  check that cannot fail is worth less than no check"; this is a check turned off
  in a way the evidence seam is blind to by construction.
- **Origin:** self-found · surfaced while reviewing
  [proposal 007](../../proposals/007-ts-expose-terminalbuilder-declared-state.md),
  which carries a consuming project's measurement of this loophole firing in
  production. Three review lenses (architect, product, enforcement) reached it
  independently. **This is not [proposal 007](../../proposals/007-ts-expose-terminalbuilder-declared-state.md)'s ask** — 007 asks for a read
  accessor; this is the defect its evidence exposed, and it needs no
  `**Implements:**` line.
- **Reported:** 2026-09-03
- **Placement (2026-10-20):** stays its own bug, homed with Proposed
  [ADR-018](../../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md), whose
  rule 1 makes it "an application of rule 1 (the universal half)" and whose C1 row names it. It is
  about what an exclusion suppresses, not what identifies a finding, so no child of [plan 0346](../../plans/0346-a-finding-is-identified-by-the-code-it-matched.md) owns it.

## Symptom

```ts
tsconfig(p).requires({ strict: true }).excluding(/.*/).check()
```

Against a project whose `tsconfig.json` has `strict: false`, that is green. No
violation, no stderr line, no configuration finding — and if the run prints a
denominator it is the full one, because `examined` counts the requirements the
rule declared, not what survived filtering.

The same shape silences any family. `.excluding(/.*/)` on a `classes()` rule with
real violations produces the same silence.

## Root cause

At the native cutover the exclusion filter is in eess-kernel-native
(`crates/eess-kernel-native/src/filters.rs` `exclude`, about lines 382-470) and still runs after the
evidence floor, so a catch-all exclusion stays silent and green;
`packages/ts/src/core/terminal-execution.ts` is removed and the cited rule-builder, terminal-builder
and execute-rule lines are calls into the engine.

**Exclusions are applied after the evidence gate, and no floor reads post-filter
cardinality.** Verified structurally, not assumed:

| step                                                    | where                                                                                                                                 |
| ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| `examined` is computed from the predicate-filtered set  | `packages/ts/src/core/rule-builder.ts:379` — `const examined = filtered.length`                                                       |
| `evidenceFloor(...)` runs on the **raw** collect result | `packages/ts/src/core/terminal-execution.ts` lines 66-70 at 8595143                                                                   |
| `.excluding()` is applied afterwards                    | `violations()` → `applyFilters(raw, this.filterContext())`, `packages/ts/src/core/terminal-builder.ts` line 892 at 8595143 and `:914` |

So `{ violations, examined }` — the seam [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md)
exists to make a pass constructible from — never sees the suppression. `examined`
does not decrease. The rule looks like one that examined everything and found
nothing.

## The asymmetry, which is the finding

eess already discloses the **opposite** case, and says so as a principle:

- `packages/core/src/silent-exclusion.ts:22` — _"By default, `.excluding()` warns
  when a pattern matches zero violations (stale-exclusion detection)."_
- `packages/core/src/comment-suppression.ts:4` states it as the pipeline's rule —
  _"Every other filter in the pipeline discloses itself."_
- `orphanExclusions()` (`packages/ts/src/core/orphan-exclusions.ts` line 136 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/eval/diagnose.rs`)) makes "an
  exclusion comment naming no live rule" a first-class finding.

All three are the "an exclusion that does **nothing**" direction — which is
fail-**closed**: the finding still fires, CI is still red. Nobody has built the
"an exclusion that does **everything**" direction, which is fail-**open**.

**The library predicted this exact moment.** `packages/ts/src/core/execute-rule.ts` lines 218-232 at 8595143,
verbatim (the bold on the last sentence is this record's, not the source's):

```text
"Unused exclusion" above it warns about a pattern that silences NOTHING
(fail-closed — the finding still fires, CI is still red), while this warns about
a pattern that silences MULTIPLE real findings and every future one on the same
edges (fail-open — a green `check()`, one stderr line). ADR-009 states the
primary consumer does not read warnings. Kept advisory here, matching plan
0104's own review resolution — **but the asymmetry is real and worth
re-litigating if this loophole is measured firing in practice, not settled by
the precedent alone.**
```

_Corrected 2026-09-14:_ the source, and this quote of it, cited ts-archunit's ADR-008 by its bare number (reworded 2026-10-28, [plan 0542](../../plans/completed/0542-this-repositorys-record-mentions-are-migrated.md)'s lane 4: the
number in the form the record-mention gate reads as ts-archunit's). [ADR-008](../../../adr/008-caller-owns-reporting.md)
discusses the `warn` report mode, but it does not say the primary consumer does not
read warnings; that is [ADR-009](../../../adr/009-agent-first-failure-surfaces.md)'s
Context, point 1. The misnumbering is carried over from ts-archunit, and ts-archunit's ADR-008 is
eess's [ADR-009](../../../adr/009-agent-first-failure-surfaces.md). This corrects one site; the other 35 are
[0303](../0303-ts-archunit-adr-numbers-persist-in-eess-comments.md). The pointers into
`packages/ts/src/core/execute-rule.ts` in this record, and the one into the kernel
copy, were refreshed the same day — they had drifted by up to seventeen lines.
[0298](../0298-an-exclusion-that-absorbs-several-subjects-says-nothing.md) is the
partial-match half of this record.

[Proposal 007](../../proposals/007-ts-expose-terminalbuilder-declared-state.md) is that measurement arriving. It carries a consuming project's
tracker entry for this loophole firing in production, and proposes to hand the
consumer private state so they can build the detector — which is why this record
exists instead.

**And the existing advisory is narrower than that comment implies.** It only
accumulates for cycle-edge identities — `packages/ts/src/core/execute-rule.ts` line 193 at 8595143,
`if (v.identity?.startsWith('cycle-edge::') === true)`. So for a `TsconfigBuilder`
rule with a catch-all exclusion and a drifted config: `matchIndex >= 0`, so no
unused-exclusion warning; no cycle-edge identities, so no advisory. **Zero output.**

## The clause to decide

> An exclusion that suppressed every violation a rule produced is a configuration
> finding, not a silence.

- **Tier 1** — statically decidable from the filter's own bookkeeping.
- **The measurement already exists.** At the reporting loop
  (`packages/ts/src/core/execute-rule.ts` line 205 at 8595143) the filter already holds the
  pre-filter count, the post-filter count, `matchedPatterns`
  (`:149` — which indices matched anything), `refusedPatterns` (which hit a
  `bypassFilters` finding) and `silentIndices`. The predicate is a subtraction
  over numbers already in scope: _a rule that produced ≥1 non-`bypassFilters`
  violation and retained 0 after exclusion filtering._ The only reason it is not
  reported today is the plan-0104 precedent recorded at `:218-232` — a plan
  number no document in this repo carries, see
  [0303](../0303-ts-archunit-adr-numbers-persist-in-eess-comments.md) — not a
  missing measurement.
- **Unsuppressable**, like every other [ADR-010](../../../adr/010-a-pass-is-constructed-from-evidence.md) configuration finding — a finding
  about the rule's own instrument, not about what it examined.

## Break class

A fix must fail when:

1. A rule that produces at least one real violation retains zero after its own
   exclusions, and the run is green. (`.excluding(/.*/)` over a genuinely
   violating fixture.)
2. And it must **not** fire when an exclusion legitimately suppresses _some_ of a
   rule's violations, which is what `.excluding()` is for; nor when the rule
   produced none to begin with, which is the stale-exclusion case already
   covered; nor on a `bypassFilters` configuration finding, which exclusions
   already refuse (`packages/core/src/execute-rule.ts` line 67 at 8595143).

(2) is what makes this narrow rather than a ban on `.excluding()`.

_Added 2026-09-14:_ [0298](../0298-an-exclusion-that-absorbs-several-subjects-says-nothing.md)
records the partial case (2) excludes — one pattern silently absorbing several
subjects — and one of its candidate fixes fires exactly where (2) says a fix must
not. The two records need one decision about what an exclusion must disclose,
recorded once; this clause should then point at that decision rather than stand
beside a contradicting one.

## Notes for whoever fixes this

- `silent()` is the sharp edge. `recordExclusions`
  (`packages/core/src/silent-exclusion.ts:56-69`) unwraps `silent(pattern)` into
  the same `_exclusions` array, recording only the index in `_silentIndices`. A
  `silent(/.*/)` catch-all is **strictly more dangerous** than a bare one, because
  it also suppresses the one warning eess does emit. Decide explicitly whether
  `silent()` should be able to silence this finding too — the honest answer is
  probably no, since `silent()` exists to quiet the zero-match warning, not to
  license a catch-all.
- The same state exists on both `TerminalBuilder`s
  (`packages/core/src/terminal-builder.ts:59`, `packages/ts/src/core/terminal-builder.ts:124`)
  and both are public root exports. Fix it once, in the kernel, or
  `eess-md`/`-mermaid`/`-gherkin`/`-crossvalidate` keep the hole. Note [ADR-013](../../../adr/013-the-kernel-takes-the-fact-not-the-project.md) and
  [plan 0188](../../plans/0188-unify-the-duplicated-engine-modules.md) are already
  unifying these two copies — land it where that plan is heading, not beside it.

## Verification

- [x] Red test: a rule with a real violation plus `.excluding(/.*/)` reds, and the
      finding is unsuppressable. _Done:_ `packages/ts/tests/core/exclusions-that-suppress-every-finding.test.ts`
      and eess-kernel-native's `exclusions_that_suppress_every_finding_fail_by_name_unless_declared`.
- [x] Red test that must stay green: an exclusion suppressing _some_ violations
      does not fire it; a rule with zero violations does not fire it. _Done:_ the same two tests.
- [x] A non-vacuity row in `scripts/check-nonvacuity.mjs` (the `gates` table at
      `:1255+`), with a fixture in `scripts/nonvacuity/`'s `bad-adr.mjs` family:
      a `.rules.ts` declaring one rule that genuinely violates over a committed
      fixture source, `.excluding(/.*/)` appended. Assert the violation's
      **identity** — the new rule id — not merely that it threw; that is
      `bad-adr.mjs`'s own discipline against [bug 0109](./0109-nonvacuity-fixtures-read-a-crash-as-a-pass.md)'s class, and it matters more
      here because the rule under test is one that turns other findings off. _Done-otherwise:_ the
      row `exclusion/all-excluded` (`scripts/nonvacuity/bad-all-excluded.mjs`) builds the rule in
      process over eess-ts's `tests/fixtures/poc`, asserts the rule's id and the finding's words, and
      has the declared rule as its control; claimed by `check:arch`.
- [x] dropped-on-purpose — the subtraction is the engine's (eess-kernel-native), whose own mutation
      runs cover it, not a line of eess's to delete. _Criterion as written:_ Sabotage: delete the
      subtraction and the fixture goes green while every
      functional test stays green — the "changes silence, not behaviour" shape
      `packages/ts/src/core/orphan-exclusions.ts:58-66` documents.
- [x] Decide `silent()`'s interaction explicitly, and record the decision. _Done:_ it does not quiet
      the finding (State above; pinned by the eess-ts test's `silent() does not quiet it`).

Deferred: none

## Related

- [proposal 007](../../proposals/007-ts-expose-terminalbuilder-declared-state.md) —
  ruled `Rewrite needed`; its review names this bug as the shippable thing and the
  accessor as the secondary question.
- [0231](./0231-a-killed-nonvacuity-run-leaves-an-invisible-probe-that-reds-other-gates.md)
  — the same lens: a gate that reports something other than what is true sends the
  reader to the wrong fix.
