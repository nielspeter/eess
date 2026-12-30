# ADR-010: A Pass Is Constructed From Evidence

## Status

Accepted (2026-08-14). Implements plan
[0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md). Ported from
`ts-archunit` ADR-009
(accepted there 2026-08-06, after a defect class recurred four times on the
source project). This ADR is **prospective on eess's own kernel**: the seam it
retypes (`{ violations, examined }`) does not exist in `packages/core` today —
[plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md) Phase 4 builds it, Phase 4a builds the vacuity matrix that enforces
it behaviourally. The decision lands here, ahead of the fold: an ADR decides,
a plan implements — the same split ts-archunit's ADR-009 names
explicitly for its matrix's test inventory ("the test inventory that realises
it ... is the implementing plan's").

**Amendment proposed (2026-12-30), not yet accepted:** part 5, what a kept read may stand for. Written for the owner to read
before any of it is built ([plan 1102](../work/plans/1102-a-young-stamp-is-settled-by-what-the-path-holds.md)). Parts 1 to 4 are as
they were.

**Extended by:** [ADR-014](./014-the-emitter-refuses-a-verdict-without-evidence.md) · [ADR-016](./016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) · [ADR-025](./025-the-engines-are-native-and-the-host-languages-write-the-rules.md)

## Context

[ADR-009](./009-agent-first-failure-surfaces.md) establishes that a check
which cannot fail is worth less than no check. This ADR is that principle's
sharpest edge: **a verifier whose instrument failure is indistinguishable from
architectural cleanliness is worth less than no verifier, because it is
counted as coverage.** A dead glob, a solution-style `tsconfig` loading zero
files, a selector narrowing to nothing — every misconfiguration must not
collapse into the same output as "the architecture is clean."

`ts-archunit` closed this class wave by wave, and the mechanism behind every
wave's incompleteness is the same one [ADR-009](./009-agent-first-failure-surfaces.md) rule 5 names: **an enumeration
derived from the work in front of you does not contain the family outside your
view.** Four completed waves on the source project, each correct over its own
enumeration, each followed by a family the enumeration could not see — until
the guarantee moved from "no rule currently examined selects nothing" (a
property of the rules) to "no verdict can be constructed without evidence" (a
property of the type). eess inherits the second, structural form directly,
rather than re-running the four waves against its own corpus first — the
measured cost of re-deriving it (a class recurring on unrelated code, closed
only when it stopped being reviewed and started being unrepresentable) is the
reason to adopt the destination, not the path.

### The four waves, carried across rather than summarised

**These are `ts-archunit`'s records, not eess's** — the numbering is that
project's. They are reproduced because "four completed waves, each followed by a
family the enumeration could not see" is a conclusion, and the conclusion is not
what makes the next family findable. The pattern is: **each wave was complete over
the families in view, and each was followed by the discovery of a family outside
the view.**

| Wave                                         | What it closed                                                                                     | What was found outside it                                                                                                                                                       |
| -------------------------------------------- | -------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **v0.18.0** — discovery level                | Empty slice / crossLayer / boundary discovery fails; `.expectNonEmpty()` ships as opt-in           | Selection-level vacuity: 17 of its own dogfood rules selected nothing (ts-archunit bug 0011)                                                                                    |
| **v0.34.0** — selection level                | An unsatisfiable selector glob and an empty selection become unsuppressable configuration findings | An empty **project** was mis-blamed as a dead glob (ts-archunit bug 0048)                                                                                                       |
| **ts-archunit bug 0048's fix** — attribution | The empty-project diagnosis, correctly attributed, naming the project-references case              | The diagnosis was sited inside the dead-glob gate, so it silently inherited that gate's precondition: _the rule declares a glob_                                                |
| **ts-archunit bug 0066** — the smell family  | Nothing yet                                                                                        | Bare `smells.duplicateBodies().check()` over zero source files passes. Measured on one corpus: **401 findings reported as clean** across two apps with solution-style tsconfigs |

**`0066` is a real collision, which is the point of the prefix.** eess's own
`0066` is `work/plans/completed/0066-eess-deterministic-autofix.md` — an unrelated
document. A reader grepping the bare number lands on the wrong one, which is the
defect this branch spent a review round repairing across 177 source comments.

Two facts from that last one decide the shape of this ADR, and both are the
reason it is a type and not a check:

1. **Sharing the seam's code is not sharing its guarantee.** `SmellBuilder`
   extended `TerminalBuilder` the whole time. The family that failed open was
   _inside_ the shared base class, and failed open anyway — because the guard was
   written as a conditional fault-check (_"which of these declared globs is
   dead?"_), and every precondition of a conditional check is an early return that
   reads as green. **A guard that asks "is anything wrong?" has exits. An invariant
   that demands "prove something was examined" has none.**
2. **No enumeration derived from the work will contain the next family.**
   [ADR-009](./009-agent-first-failure-surfaces.md) rule 5's omission corollary — _code never written has no line to
   revert_ — is the mechanism of all four waves, not merely a review hazard. Every
   wave's scope was enumerated from the diffs and bug reports of the surface where
   the defect appeared. The next family, by construction, appears in none of them.

There is a third lesson in the source worth carrying, because it is about
ADR-drafting itself: the first draft of that ADR asserted a family was
"scheduled" when it had **already shipped**, because the spec's prose said so. A
binding ADR misstating which families exist is itself the argument for deriving
the enumeration from the shipped artifact rather than from anything hand-written.

Source:
ts-archunit ADR-009.

**Why this lands now.** `@nielspeter/eess`'s kernel today has no `examined`
count anywhere in its return shape — `ArchViolation[]` is the terminal type
throughout `packages/core`. A rule whose selector matches nothing and a rule
that legitimately found zero violations are the same value on the wire.
[Plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md) folds in the honest-gate machinery that closes this — the exclusion/
comment/silent/unsuppressable/orphan-detection system, the `CollectResult`
shape, `zeroSubjectsAdvice` (Phase 1's kernel-bound classification) — and this
ADR is the decision that machinery answers to.

## Decision

> **A passing verdict is constructed from evidence of examination: a
> non-empty set of examined units, counted at the family's own examining seam
> — or an explicit declared-empty token. Zero loaded source files outranks
> any token. A pass that is merely "no violations were collected" is
> unrepresentable.**

Four parts, binding on every current eess rule family (`eess-ts`'s builders,
`eess-md`'s corpus rules, `eess-mermaid`'s diagram rules, `eess-gherkin`'s
feature rules) and every future one.

### 1. Evidence is counted at the family's examining seam, and the family names its unit

"Examined" means the set a family's own semantics hands to its assertion
logic, counted where that hand-off happens — not upstream (files loaded, globs
matched, selection size before filtering are **diagnosis**, attached to the
failure so the remedy can name the actual fault, per [ADR-009](./009-agent-first-failure-surfaces.md) rule 2), and not
inside a user-authored `Condition`/`Predicate` body (a sanctioned extension
point; a user function that internally skips every subject is outside this
invariant — review-enforced residue, named honestly rather than silently
absorbed). Evidence is counted in units **iterated**, never in condition
matches — a condition-glob tripwire that iterates every subject and matches
none has non-empty evidence.

The unit differs per family and naming it is part of joining the enforcement
classification (see Enforcement): for `RuleBuilder`-based families, the
post-filter subject set handed to conditions; for `correspondence()`, the
elements each chained check reads, summed over the chain: both sides for a
`beComplete()` in both directions, the checked side for a one-way one, and the
elements a `preserveRelations()` compared.

**Amended 2026-10-21 ([bug 0400](../work/bugs/fixed/0400-a-one-way-becomplete-counts-the-side-it-never-reads.md)):
the unit was "the key sets of its two sides".** A one-way `beComplete()` reads
one side, so the other side's elements counted as evidence for a check that never
read them. Its checked side could be empty with `examined` above zero: the
zero-examined path never ran, and `.expectNonEmpty()` was never consulted. Under
§3 a one-way check over an empty checked side is still an absence assertion
satisfied by emptiness, as `.notExist()` is, so it passes unless the author
declares `.expectNonEmpty()`. Two further cases stay green undeclared, for the same reason and with the
same remedy: a `preserveRelations()` over two non-empty sides that share no key now examines zero, and
the cardinality exemption swallows it ([bug 0545](../work/bugs/0545-preserve-relations-over-sides-sharing-no-key-passes.md)).
A `correspondence()` with no check chained is the opposite: it examines zero and is not exempt, so it
fails where it used to pass.

### 2. The terminal seam's type requires the evidence

Every published family's terminal path — `.check()` / `.warn()` — flows
through one verdict site. That site's return type carries the evidence going
forward: `{ violations, examined }` in shape, the exact type left to
[plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md) Phase 4. `.check()`, `.warn()`, and `correspondence()`'s own terminal
keep their signatures; [ADR-003](./003-fluent-builder-dsl.md)'s grammar is
untouched. No free-standing verdict factory — nothing forces a terminal to
call one, which is the weakness this ADR rejects in the dogfood alternative
(see Alternatives). No suppression mechanism beyond what Phase 1
classified as kernel-bound (the unforgeable `WeakSet`-backed registries) —
each guards a distinct, named audience, and nothing may add another.

**Amended 2026-09-09 ([plan 0263](../work/plans/completed/0263-adr-014s-residual-enforcement-rows.md) Phase 4): the arithmetic was wrong.** This read
"no third … nothing may add a fourth", which counts a set of three. Measured,
there are **two** homes: `CARDINALITY_ASSERTERS` in
`packages/core/src/cardinality.ts` and `OWNERS` in
`packages/core/src/owns-empty-discovery.ts`. The gate that makes this clause
enforceable therefore caps at two — and while the sentence said "a fourth", an
author reddened on their third would have read the binding ADR as permitting it
and concluded the gate was wrong. That is [ADR-009](./009-agent-first-failure-surfaces.md) rule 1 with this document as
the accomplice, and the ordinal is removed rather than corrected to keep it from
going stale the day a third home is legitimately sanctioned.

**This is a break of eess's own extension surface for the four sibling
dialects.** They consume the kernel's `RuleBuilder`/`correspondence` seam
without subclassing it ([plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md)'s family-boundary note), so the retype is
kernel-internal for them and they inherit the honest-gate for free — no
sibling code changes to receive it, per [plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md)'s own preservation-only
obligation to the siblings (0089 and 0101 own what they do with it next).

### 3. Empty is a declaration, never a default — and no declaration outranks a dead instrument

The legitimate empty cases stay legitimate: `.notExist()` (zero matching
subjects _is_ the assertion being satisfied) and an explicit
`.expectEmpty()` / `.expectNonEmpty()` pair (asserts emptiness, fails the day
it stops being true), reaching every family through the shared terminal seam.
Absent a declaration, zero examined units is a configuration finding — failing,
unsuppressable.

Two rulings carried over unchanged, because eess's kernel has the identical
shape of gap:

- **An empty project outranks every token.** A declaration asserts a fact
  about a loaded corpus; over zero loaded source files it asserts nothing,
  and the expiry property that justifies `.expectEmpty()` never engages. Zero
  loaded source files is a configuration finding under any declaration —
  this is instrument-level precedence, distinct from and outranking
  selection-level precedence (`.notExist()` over a loaded project with zero
  matching subjects is still legitimate satisfaction).
- **Presets must thread the declaration.** A preset user does not hold the
  builder; if a preset option cannot carry the user's empty-declaration to the
  mint, their only reachable remedy is disabling the option — deleting
  coverage permanently ([ADR-009](./009-agent-first-failure-surfaces.md) rule 1's trained-suppression dynamic,
  reproduced by this ADR's own gate if unaddressed). Every eess-ts preset that
  survives the fold (`recommended`, `agentGuardrails`) must expose a
  declaration carrier reaching every check it constructs.

`@nielspeter/eess`'s kernel has no `correspondence().allowEmpty()` today
(verified — that conversion was `ts-archunit`-internal pre-fork), so this part
introduces a **new** `expectEmpty`/`expectNonEmpty` capability the siblings may
adopt later, not a conversion they are forced through — the same distinction
[plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md)'s family-boundary note already draws.

### 4. The finding names its cause's remedy

The configuration finding fires for at least three causes with three different
remedies, and [ADR-009](./009-agent-first-failure-surfaces.md) rule 2 forbids
naming one as universal: an **empty project** points at the tsconfig; a
**dead selector** names the glob; **filters excluding everything in a loaded
project** is the one judgment call — declare `.expectEmpty()` if the corpus is
legitimately below threshold, otherwise fix the filters. Each remedy is
verified to remediate ([ADR-009](./009-agent-first-failure-surfaces.md) rule 2's behavioural corollary).

### 5. A kept read is evidence only while it is what the disk holds (proposed 2026-12-30, not yet accepted)

One read of a project answers rule after rule. Between two rules a file may change, so before each rule the engine asks whether
the read it kept still is what the disk holds. That rule was decided in bug records
([0712](../work/bugs/fixed/0712-a-markdown-file-outside-the-corpus-is-read-again-for-every-resolvelink.md),
[0717](../work/bugs/fixed/0717-eess-tss-project-reuse-stamps-a-file-by-its-length-and-time-alone.md),
[0831](../work/bugs/fixed/0831-eess-py-derives-its-roots-again-for-each-rule-just-after-an-install.md)), and never here.

**As it is.** Each path the read asked about has a stamp: its kind, length, times, inode and device, or that nothing was there.
The read holds where every stamp is the disk's as it is now, and every path last changed two seconds or more before the read
began. A younger stamp proves nothing: where the file system's clock is coarse, a second change can leave it as it was.

**What is proposed.** A stamp that is too young is settled by what the path holds, and by nothing else.

- **The question is asked again.** The engine records a SHA-256 of each answer it was given of a young path: a file's bytes, a
  folder's entries, a link's target, a real path, the error where it could not be read. In the check it asks again and compares.
  One answer that differs, and the read does not hold.
- **No record is no evidence.** A young path that nobody recorded an answer for never holds: what a host stamped for itself is
  one. The question what a path is (a file, a folder, a link) is the one that needs no digest, for the stamp holds its answer. It
  is recorded as that question, and the engine gives its caller the kind alone.
- **The comparing ends by the rule that stands.** A check in which every path of the read is equal moves the read's beginning to
  the clock as it was before that check, and the two seconds are counted from there. One path that is not equal, and nothing moves.
- **A read that met a change while it was made never holds**, whatever its bytes say after.

**What can still go unseen.** A change made after the check is seen by the next rule and not by this one, as today; the check
takes longer than today's where many paths are young, so that moment is longer. A disk whose clock is not this machine's can
make a young path look old, as today.

**Refused.** One read for one run, whatever its stamps
([spike 1074](../work/spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md), option D), and a window
shorter than two seconds: each lets a green rest on a stamp that proves nothing.

### Enforcement methodology

Two layers, differently derived ([ADR-009](./009-agent-first-failure-surfaces.md) rule 5 applied to this ADR's own
claim). **The compiler** enforces the construction: no evidence, no build.
**The vacuity matrix** ([plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md) Phase 4a) enforces the behaviour of the
shipped artifact — every published check-constructor, probed bare on
`.check()` and `.warn()` over a zero-file project, must fail. Enumerated from
the `package.json` exports map, imported from `dist`, recursing into
namespace-object exports — the one list a published surface cannot avoid
joining, per Phase 4a's own design. A `KNOWN_FAIL_OPEN` ratchet that may only
shrink names any constructor not yet closed as a declared, tracked debt —
never a silent green.

**Blast radius ([ADR-009](./009-agent-first-failure-surfaces.md) rule 6):
published API.** Every `@nielspeter/eess*` export is a published entry point
strangers depend on — guard the guard: adversarial review of the matrix,
mutation of the seam.

## Consequences

### Positive

- Fail-open becomes unwritable, not just unwritten, for every current and
  future eess rule family.
- The manifesto's Tier/Status honesty gets a structural backstop: a `gated`
  clause whose mechanism silently examines nothing can no longer read as
  proof.

### Negative

- **A retype breaking change**, ridden through [plan 0088](../work/plans/completed/0088-fold-ts-archunit-into-eess.md)'s own breaking-release
  authoring (Phase 7) rather than shipped ad hoc.
- **Authoring friction is the mechanism, so it is budgeted, not apologised
  for.** A new rule family must thread evidence from its examining seam to the
  verdict; that thread is the guarantee, not overhead to trim.
- **The declaration has churn and granularity costs.** A sometimes-empty
  corpus goes red twice — once undeclared, once when `.expectEmpty()` expires
  on the first qualifying match — and the token is per-rule while emptiness is
  per-project, a real cost a monorepo with many rule files pays.
- The matrix depends on a fresh build and a hand-maintained classification —
  mitigated, not removed, by its own completeness check (an unclassified
  export fails).

## Alternatives Considered

### Dogfood it — an eess-ts rule that every terminal routes through the guard

Rejected as the primary, for the reason ts-archunit's bug 0066 measured:
"every terminal calls X" guards the wrong layer. A family can share the base
class and still fail open behind a precondition inside it. The compiler
enforcing a required seam type is strictly stronger than a lint asserting a
call exists. Worth keeping as a belt-and-braces check once the seam exists;
not a substitute for it.

### Runtime assertion only — throw when a verdict is built without evidence

Rejected as the primary, for the same reason [ADR-005](./005-no-any-no-type-assertions.md)
exists: the compiler is available, and evidence the compiler checks does not
rot. Acceptable as a fallback only at boundaries the type shape genuinely
cannot reach.

### A third state — permanent "empty is fine", `allowEmpty` generalised

Rejected. It is the silent-green hatch by another name: a check carrying it
can never fail on its corpus going quietly unmeasured, which is the exact
shape this ADR exists to make unrepresentable.

## Notes

Ported from `ts-archunit` ADR-009 rather than independently re-derived — see
Context. The source ADR's wave history (four recurrences of the vacuous-pass
class, specific bugs and plans on that project) is not reproduced here for the
same reason [ADR-009](./009-agent-first-failure-surfaces.md)'s Notes give:
it is not eess's history, and citing it as if it were would misattribute the
discovery. What is reproduced is the structural decision — evidence
constructed at the seam, empty as declaration, instrument-level precedence —
which is the transferable part.

The honest limits, named rather than silently exceeded: **adequacy** — a
family can examine 500 subjects and still assert nothing worth knowing;
[ADR-009](./009-agent-first-failure-surfaces.md)'s rules own that, this ADR
does not. **Provenance** — the compiler checks evidence is present and the
matrix checks the zero-file cell; evidence wired from the wrong layer
(counting files loaded instead of subjects examined) satisfies the letter over
a fiction, and only review catches that, family by family, with [ADR-009](./009-agent-first-failure-surfaces.md) rule
5's question. **User conditions** — a `defineCondition`/`definePredicate` body
that internally skips every subject is invisible to a seam that counts what
was handed to it. Unrepresentable vacuity is the floor, not the ceiling.

## Enforcement

| Clause                                                                                                                                                                    | Tier                                                                     | Mechanism                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Status    |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------- |
| Terminal seam requires `{ violations, examined }` evidence to construct a pass                                                                                            | 1                                                                        | compiler-checked return type: `CollectResult` (`packages/core/src/terminal-builder.ts:20`) is the abstract `collectViolations()`'s return type (`packages/core/src/terminal-builder.ts:322`) — every subclass across every dialect must construct it, or the build does not compile                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | `gated`   |
| Every published check-constructor fails over a zero-file project (the vacuity matrix)                                                                                     | 2 (behavioral — the harness _executes_ constructors, not a static claim) | `scripts/vacuity-matrix.mjs`, wired as `check:vacuity` in `package.json` and into `npm run validate`. It probes eess-ts's constructors over a zero-file project, and every sibling dialect's (eess-md, eess-mermaid, eess-gherkin, eess-crossvalidate) over that dialect's own empty input. It probes the kernel's own `correspondence()` too. Every other exported function is a kernel re-export or listed with a reason (a reviewer's judgement, made checkable by the reason), or the matrix fails ([bug 0403](../work/bugs/fixed/0403-the-vacuity-matrix-probes-one-dialect-of-five.md)). Its own non-vacuity proofs are `scripts/nonvacuity/bad-vacuity-matrix.mjs` (a mutated copy with `KNOWN_FAIL_OPEN` stripped, asserted to redden) and `scripts/nonvacuity/bad-vacuity-matrix-sibling.mjs` (a sibling probe made fail-open, and an export dropped from the accounted list). The ratchet's dated entries are the honest record of known debt, not a silent exception                                                                                                                                                                                                                                             | `gated`   |
| The kernel-bound suppression registries are a closed set                                                                                                                  | 1                                                                        | `arch.internal.rules.ts`'s `eess/no-new-kernel-registry`: no module under `packages/core/src/**`, other than the two named homes, constructs a `WeakSet`. Denominator 58 modules examined at authoring, of which 56 are in the enforced set — exclusions filter violations, not the population, so the two homes are inside `examined` and outside what the rule can fail on. The live figures are the rule's to print, not this row's to pin. **Two mechanisms, because the rule alone cannot see two shapes of a new home.** It excludes the homes by path, so a second registry added INSIDE one is invisible, and growing the exclusion list silently exempts a real one — both measured by review. `check:nonvacuity`'s `arch/no-new-kernel-registry` therefore also takes a **census**: exactly two `new WeakSet` under `packages/core/src`, one in each named home, counted independently of the rule's own exclusions — a clause about a population needs a mechanism that counts the population. It asserts by rule id **at error severity** (a `.asSeverity('warn')` downgrade left every other arm green), and holds the `WeakMap` control: `packages/core/src/selection-memo.ts`'s memo caches must stay quiet. | `gated`   |
| Zero loaded source files outranks any `.expectEmpty()` declaration                                                                                                        | 2                                                                        | `TerminalBuilder.evidencedViolations()`'s `sourceEmpty === true` precedence branch (`packages/core/src/terminal-builder.ts:236`), checked _before_ `.expectEmpty()`/`assertsCardinality()`; `packages/ts/tests/core/the-floor.test.ts` · `it('empty project + .expectEmpty() still reports the PROJECT, never the declaration')`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `gated`   |
| A cardinality rule's selector fault outranks a declaration ([bug 0460](../work/bugs/fixed/0460-the-kernel-exempts-a-cardinality-rule-before-it-looks-for-a-dead-glob.md)) | 2                                                                        | the kernel hook `cardinalitySelectorFault()` in `packages/core/src/terminal-builder.ts`, asked after an empty source and before `.expectEmpty()` and the cardinality exemption; eess-md's corpus builders answer it (eess-md-native answers it since the native cutover, which deleted packages/md/src/model/selector-fault.ts and retired the test of the hook in `packages/md/tests/selector-fault.test.ts`, "a marked condition behind an anchored folder glob reds instead of passing"; eess-md-native's recorded case eess-md/selector-fault.json#29f68a192015 in proto/conformance/cases pins it). packages/core/tests/cardinality-selector-fault.test.ts at 8595143, the test titled "the selector fault outranks an expectEmpty declaration, and the receipt claims no declaration", retired at the native cutover with the TypeScript kernel; the kernel's recorded cases rules/eess-core/cardinality-selector-fault.json#1964ed07fa29 and kernel/notExistCondition.json#4927191a00c0 pin it, in proto/conformance/cases (eess-kernel-native replays them)                                                                                                                                                         | `gated`   |
| A one-way correspondence counts only the side it checks ([bug 0400](../work/bugs/fixed/0400-a-one-way-becomplete-counts-the-side-it-never-reads.md))                      | 2                                                                        | `CorrespondenceBuilder.collectViolations()` sums each check's own count (`packages/core/src/correspondence.ts`). `packages/core/tests/correspondence.test.ts`, the tests titled "a left-to-right beComplete() over an empty left side reds its expectNonEmpty() declaration" and "expectEmpty() on a one-way check does not expire because the side it never reads holds something" (cited by path: `check:crossval` resolves titles in eess-ts's tests only, [bug 0262](../work/bugs/0262-an-adr-cannot-cite-a-kernel-test.md)); end to end, `scripts/nonvacuity/bad-crossval-adr-empty.mjs` runs `check:crossval` over ADRs citing no test, in `check:nonvacuity`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | `gated`   |
| Every surviving eess-ts preset threads an empty-declaration carrier                                                                                                       | 2                                                                        | same vacuity matrix as the row above — it probes every published preset's bare, minimal type-correct call and classifies `fail-open`/`other-throw`/`config-finding`; a preset not threading the carrier shows as `fail-open` and either fails the build or must carry its own dated `KNOWN_FAIL_OPEN` entry, the same honest-debt discipline as above                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `gated`   |
| The configuration finding names its cause's remedy, verified to remediate                                                                                                 | 2                                                                        | Both halves now built. Remedy _message_ correctness and cause-specificity: `packages/ts/tests/core/assertion-gate.test.ts` · `it('NO remedy may name a mechanism that does not remediate')`. The "verified to remediate" half — the fixture this row recorded as missing — arrived with [plan 0165](../work/plans/completed/0165-integrate-the-copied-ts-archunit-engine.md)'s engine adoption: `packages/ts/tests/builders/slice-rule-builder.test.ts` · `it('EVERY remedy is true: applying what each message says fixes the rule')` fires each discovery-failure branch, applies the transformation that branch's own message recommends, and asserts discovery recovers                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | `gated`   |
| Part 5, proposed: a young path whose answer is another than the one recorded makes the read not hold, for each question the stamp does not answer                         | 2                                                                        | tests to be written in `native/crates/eess-kernel-native/src/door.rs`, through the real door: another text of the same length with its time set back, a folder's entries, a link's target; a sabotage row for the comparison                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `pending` |
| Part 5, proposed: a young path with no recorded answer makes the read not hold, a host's own stamp among them                                                             | 2                                                                        | a test to be written in `native/crates/eess-kernel-native/src/door.rs`, and the one that stands there for a host's stamps                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `pending` |
| Part 5, proposed: who asks what a path is gets its kind and nothing else of it                                                                                            | 1                                                                        | the return type of the door in `native/crates/eess-kernel-native/src/door.rs`: a caller that reads a length or a time does not compile                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `pending` |
| Part 5, proposed: a read's beginning moves only by a check in which every path was equal, and a read that met a change while it was made never holds                      | 2                                                                        | tests to be written in `native/crates/eess-kernel-native/src/door.rs`, the clock given to the check, and a sabotage row for each                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `pending` |
