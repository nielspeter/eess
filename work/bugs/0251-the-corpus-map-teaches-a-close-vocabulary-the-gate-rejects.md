# Bug 0251: `work/README.md` teaches one close vocabulary where the gate declares three disjoint ones

## Status

- **State:** Draft — split out of [0108](./fixed/0108-work-readme-lanes-table-lists-one-lane.md)
  on architecture review's advice; measured, not fixed.
- **Severity:** Medium — **the map teaches exactly what the gate was built to
  refuse.** A newcomer following it closes a bug as `Done` and gets a red
  `check:ledger` the map cannot explain.
- **Origin:** self-found · the working-method reviewer's first run, on the very
  change that created it ([0250](./fixed/0250-the-review-roster-has-no-working-method-lens.md)).
- **Reported:** 2026-09-04

## Why this is not part of 0108

0108 is about the **Lanes** table listing one lane where four exist. This is the
**State-token** table beneath it. They share a filename and nothing else:

|                | 0108                      | this record                          |
| -------------- | ------------------------- | ------------------------------------ |
| wrong table    | Lanes                     | State tokens                         |
| binding needed | table ↔ real directories  | table ↔ `check-ledger.mjs`'s `LANES` |
| blocked on     | ~~0249~~ — met 2026-09-04 | the `LANES` refactor (below)         |

Architecture review's call was _split, don't widen_: bundled, the record is
closable in neither half — the constraint this repo already applies to plan
phases. An earlier version of this work widened 0108 instead, and its Fix section
then had to carry two deliverables of different sizes with different
prerequisites.

## Symptom

`work/README.md` presents one four-token vocabulary — `Draft` / `Ready` / `Done` /
`Won't-do` — as _the_ close convention. `scripts/check-ledger.mjs` declares three
deliberately **disjoint** ones:

| lane      | states                                            | terminal           |
| --------- | ------------------------------------------------- | ------------------ |
| plans     | Draft, Ready, **Open**, Done, Won't-do            | Done, Won't-do     |
| bugs      | Draft, Ready, **Fixed**, **Rejected**, **Parked** | Fixed, Rejected    |
| proposals | Draft, **Promoted**, **Rejected**                 | Promoted, Rejected |

Measured across `work/`: dozens of records carry `Fixed`, three carry `Promoted`,
two carry `Parked`. **None of the three appears in the map.**

The separation is load-bearing, not incidental — the gate says so itself:

> They are scanned separately because a union would let a plan marked `Fixed`
> pass as a known state — the precision this gate exists for.

So the one-screen map teaches precisely the union the gate refuses.

## The exported method has the same defect, and worse

`kit/` ships this repo's working method to other projects. Measured:

- `kit/templates/work/README.md` teaches the same single union vocabulary.
  **Corrected 2026-09-12 — this bullet grades the kit against the wrong gate.**
  Measured against the gate an adopter actually runs (`honestyAtClose` on its
  defaults), that vocabulary is `DEFAULT_STATES`
  (`packages/md/src/rules/ledger.ts:72`) character for character, terminal tokens
  included. It is agreement, not drift.
- `kit/templates/plan.md` gives `Draft · Ready · Done · Won't-do`, **omitting
  `Open`** — so the kit contradicts itself.
- `kit/skills/close/SKILL.md` gives `**State:** Done` for every lane — **wrong when
  written, not drifted** (the carve-out below predates this record by twelve days);
  see the amendment.
- **`Fixed` appears zero times across all three.**
  **Corrected 2026-09-12 — not a defect.** `Fixed` is _this repo's_ word. The kit's
  method closes a bug as `Done` into `fixed/`, and that passes on the defaults. The
  exported method is not obliged to export this repo's lane vocabulary.

Fixing only this repo's copy leaves the exported method wrong.

### Amendment 2026-09-12 — the close skill now writes a token no kit list contains

The third bullet above was **wrong the day it was written**, not drift, and what
replaced it is sharper than what it said. `kit/skills/close/SKILL.md:62-66` carries a proposals paragraph: "A
proposal is not 'done', it is _dispatched_: `Promoted` … or `Rejected`." It
entered the kit in commit `488931a` on 2026-08-23, twelve days before this record
was filed, and was missed on the first pass.

So the exported method does not merely teach one union where the gate declares
three. It **instructs an author to write a token that appears in none of its own
lists** — `Promoted` is absent from `kit/templates/work/README.md:38`, absent from
`kit/templates/plan.md:17`, and absent from `DEFAULT_STATES`
(`packages/md/src/rules/ledger.ts:72`). An adopter following the kit exactly, and
wiring `check:ledger` the only way the kit describes, reds on the first proposal
they close.

That is the same defect this record already files, at its sharpest available
instance, and it is the one to write the red test against.

At the native cutover `DEFAULT_STATES` and `DEFAULT_DONE_FOLDERS` are in eess-md-native
(`crates/eess-md-native/src/ledger_preset.rs`, about lines 29 and 15), not
`packages/md/src/rules/ledger.ts` (about lines 86-88); they still lack `Promoted` and
`proposals/promoted/`.

**The divergence is narrower than this record's opening claims, and it is one
paragraph.** Measured against the preset defaults, the exported method agrees on
three of its four lanes, on both axes: `plans/completed/`, `bugs/fixed/` and
`support/delivered/` are all in `DEFAULT_DONE_FOLDERS`
(`packages/md/src/rules/ledger.ts:70`), and the taught tokens are the default ones.
Only the proposals paragraph diverges — `Promoted` is in no kit list, and
`proposals/promoted/` is in no default.

And it describes a lane the kit does not ship. `kit/bootstrap.mjs:45` seeds
`README.md`, `plans/ROADMAP.md` and `bugs/BUGS.md`; there is no proposals template,
no proposals board, and no proposals skill among the seven in `kit/skills/`. The
paragraph even asserts "Gated: a `Promoted` proposal that names no owner … is a
violation, not a state" — a gate implemented here as `scripts/lib/proposal-ruling.mjs`
and shipped in the kit not at all. **The exported method promises enforcement it
never installs, for a lane it never creates**, which may make the fix a deletion
rather than a binding.

The _message_ half of that divergence — what the gate says when it fires — is a
`packages/md` defect and belongs with the other ledger messages in
[0283](./0283-ledger-findings-name-no-remedy-and-one-names-a-false-cause.md), not
here.

**Provenance.** This amendment began as a separate record, filed 2026-09-12 from
an external report and rejected the same day when review found it duplicated this
section. It measured less than this record already had, and it graded the kit
against the wrong gate — the error the first and fourth bullets above now carry
corrections for. It is kept, with its reasoning and the two external measurements
it verified, at
[`rejected/0282`](./rejected/0282-the-kit-teaches-a-state-vocabulary-its-own-gate-rejects.md)
rather than deleted, per this lane's rule.

## Two prerequisites, one of which is code

1. ~~**`work/README.md` must be inside a `check:corpus` root**~~ — **met
   2026-09-04.** [0249](./fixed/0249-most-of-work-is-outside-every-corpus-root.md)
   widened the roots to `work/**`, so the document is live and a binding rule
   would examine real rows rather than reporting green over zero.
2. **`LANES` is not importable, and adding `export` will not fix it.**
   `scripts/check-ledger.mjs:49` declares it as a bare `const` in a module with
   top-level side effects — it runs the whole scan at `:84`, walks `work/` at
   `:107`, and calls `process.exit` at `:167` and `:228`. Importing it to build a
   correspondence would run the gate and could exit the rule's process. The
   vocabulary has to be extracted to `scripts/lib/` first, the way
   `lane-coverage.mjs` and `finished-not-closed.mjs` already are.

   Architecture review found this; neither 0108 nor the first draft of this
   finding named it.

## Fix (not built)

1. Replace the single table with the three lane vocabularies, terminal states
   marked.
2. Extract `LANES` to `scripts/lib/`, then bind the table to it with `rows()` +
   `correspondence()` — the same shape `spec.rules.ts` already uses to join a
   `rows()` selection against a hand-built one. A token taught here that the gate
   would reject then fails `check:corpus`.
3. Decide what the kit can carry. A fresh `kit/`-bootstrapped project starts with
   one lane, so lane-specific vocabularies may not be portable as-is — that is the
   open question, not a detail.
4. A `check:nonvacuity` row, or the binding is a claim rather than a check.

## Verification

- [ ] Red first: a token in the map that no lane declares fails `check:corpus`.
- [ ] The reverse: a lane vocabulary the map omits fails too.
- [ ] The rule reports a non-zero denominator, so it is visibly not the
      zero-row rule 0249 warns it would be today.
- [ ] The kit's three copies agree with whatever is decided, or the record says
      why a portable kit cannot carry lane-specific vocabularies.

## Related

- [0108](./fixed/0108-work-readme-lanes-table-lists-one-lane.md) — the other half of the
  same document, split from this on review's advice.
- [0249](./fixed/0249-most-of-work-is-outside-every-corpus-root.md) — the root gap
  both halves were blocked on, closed 2026-09-04.
- [0250](./fixed/0250-the-review-roster-has-no-working-method-lens.md) — the lens
  whose first run found this.
- [0260](./0260-three-lane-declarations-and-nothing-compares-them.md) — the
  structure this record is one field-slice of: the lane set, its vocabulary and its
  done-folders are each declared more than once and nothing joins any of them.
- [rejected/0282](./rejected/0282-the-kit-teaches-a-state-vocabulary-its-own-gate-rejects.md)
  — filed against this same section and rejected; kept for the two external claims
  it verified.
- [0283](./0283-ledger-findings-name-no-remedy-and-one-names-a-false-cause.md) —
  what the gate _says_ when the kit's divergence fires.
- [0151](./0151-honesty-at-close-options-undiscoverable-past-source.md) — the kit
  documents none of `honestyAtClose`'s options and ships no reference script, which
  is why an adopter meets every one of these defaults without a way to override it.
