# Plan 0649: md: a code reference resolves at its lines

## Status

- **State:** Draft — held 2026-11-14 by its review (below), to be rewritten once A2's plan exists;
  authored 2026-11-09 from
  [proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md)'s ask A1, as
  ruled in its fourth Review. It is the third of three plans that own A1, and is built after plans
  [0647](./completed/0647-md-a-mention-reading-that-keeps-backticks.md) and
  [0648](./completed/0648-md-a-code-reference-still-appears-in-its-file.md).
- **Implements:** [proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md)
  (ask A1: the line condition and the contract)
- **Priority:** High. It catches a cited line that has drifted off the code it names, and a line
  that names it only in a comment or a string.
- **Effort:** Large, about four hours. It is one delivery: the contract has no consumer without
  the condition, and the condition no input without the contract.
- **Created:** 2026-11-09
- **Decided, each overrulable:** the contract and the rules are [proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md)'s section "Ask A1,
  rewritten 2026-11-09", as amended after its fourth review. This plan copies what it builds from
  that section and does not reopen it, except for what
  [plan 0648](./completed/0648-md-a-code-reference-still-appears-in-its-file.md)'s review changed (2026-11-10):
  - **No `externalRoots`.** The shared classifier is in-corpus only, so a cited path the corpus does
    not hold is broken under this condition too, a finding, never a skip. [Proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md)'s acceptance
    criterion for an external file not covered by the facts falls away with it.
  - **The required groups are `name`, `path` and `line`.** The shared requirement check takes the
    list of groups its condition needs; [plan 0648](./completed/0648-md-a-code-reference-still-appears-in-its-file.md)'s file condition needs only `name` and `path`.
  - **The condition is `resolveAtTheCitedLines`**, renamed from `resolveAtTheirLines`.

## Problem

A cited file can still hold a name while the cited line no longer does. Over this repository's
before-form pairs, the line rule below finds 105 that hold as code and 64 that lie in the named
declaration's doc comment, and reds 285: 62, 35 and 138 live ([proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md), the fourth review).

Text cannot judge a line. It is green on a doc comment that only mentions the name, and red on a
correct import or use. So the condition takes code facts from the caller, as `beLinked({ fix })`
takes its targets, and eess-md never imports a parser.

## Phase 1 — the contract

`CodeFacts` and `CodeName` are exported from the eess-md root, as the proposal gives them. In
outline:

- `coverage: ReadonlySet<string>`: a file is in it only when every declaration, import, use and
  attached doc comment in it is listed.
- `names: readonly CodeName[]`.
- `CodeName` is a discriminated union. A declaration carries required keys `end`, `scope`,
  `container` and `doc`, with `null` where absent, and `doc` must end before `line`.

The type's doc states the producer's obligations:

- `{@link X}` is never a use;
- `doc` is the attached doc comment only, never leading trivia or a file header;
- `line` is the name's own line, and a decorator's line is not it;
- `member` never means an object-literal key;
- paths are relative to the corpus's `cwd`, in POSIX form;
- lines are 1-based.

## Phase 2 — the facts' emptiness and coverage, read by the builder

- **The registry.** `resolveAtTheCitedLines(code)` registers `code` on itself, in a registry shaped
  like `declaresSections` (`packages/md/src/model/section-declarations.ts` line 24 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-md-native/src/sections_rule.rs`)).
- **The read.** `MentionRuleBuilder.collectViolations` (`packages/md/src/builders/mentions.ts` line 141 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/mentions_rule.rs`))
  reads the registered facts.
- **An empty `coverage`** is reported once, by the kernel's `withSourceEmpty` (`@nielspeter/eess/internal`,
  [plan 0652](./completed/0652-the-empty-source-helper-moves-into-the-kernel.md)), never a third copy
  of its two branches. It outranks `.expectEmpty()`.
- **When the facts loaded something**, two configuration findings can follow:
  - "the code facts (`label`) cover none of the N files these references cite", when at least one
    reference is examined. It replaces that rule's per-file not-judged findings.
  - a covered file the facts hold no name for, once per file, instead of a red for its references.
- **A `doc` span that does not end before its declaration's line** is a configuration finding of
  the facts, once per name.

## Phase 3 — the condition

Each mention is checked as in [plan 0648](./completed/0648-md-a-code-reference-still-appears-in-its-file.md):
its requirements and the path classifier come first. Then:

_Noted at [plan 0648](./completed/0648-md-a-code-reference-still-appears-in-its-file.md)'s build review (architect), for this phase:_

- **Move, do not copy.** The ambiguous, broken and self-citation findings are built inline in
  `packages/md/src/conditions/appear-in-the-cited-file.ts`; this condition needs them too, so they
  move into `packages/md/src/conditions/code-reference.ts` first.
- **The code-span requirement is fixed to `name` and `path`** (`readReference`); this condition also
  needs `line` inside a code span, so the list becomes the caller's, as the required groups already
  are.
- **The parsed reference carries no line**, and `referenceFinding` builds a per-mention finding;
  this condition needs the cited line, and a per-file finding for an uncovered file.

- **Not judged.** A cited file outside `coverage` gets one not-judged
  finding per file per rule, marked `bypassFilters` and failing `.warn()`
  ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) clause 5). Its
  remedy: "F is not in the code facts' coverage. Cover it, or leave its references out with
  `.that()`; `.excluding()` cannot drop this finding."
- **Judged by the first cited line.** The reference holds when that line holds a `CodeName` of the
  name of any kind, or lies in the doc comment of a declaration of the name.
- **Otherwise one finding,** with the proposal's remedy for its class:
  - declared once at `module` or `member` scope, with both lines named and never "move to N";
  - imported, not declared;
  - used, neither declared nor imported;
  - declared more than once, or only as a local;
  - text-only;
  - a body line, using `end`;
  - a range whose first line misses, naming the declaration and the use inside the range;
  - no fact of the name in the file, with the rename remedy.

## Phase 4 — the examples and the binding

- `examples/md/a-code-reference-resolves-at-its-lines.test.ts`. Hand-built facts are given by
  value. The stock pattern runs the rule at `.warn()`, and one left-out file is listed with
  `.that().satisfy(not(predicateHaveTextMatching(…)))`, never derived from `code.coverage`.
- **The fixtures, by value:**
  - Appendix B's correct holders, less h30 and h05;
  - the 16 doc-comment rows of
    [spike 0646](../spikes/0646-what-ask-a1-of-proposal-021-reads-and-judges.md)'s sample, with
    the two disputed ones recorded as such;
  - h30 and h05, each asserting its red and its remedy;
  - one fixture for each class above.
- **The binding.** `examples/cross-dialect.md-ts.test.ts` gains a type-level assignment of a
  hand-written producer's output to `CodeFacts`. This is the binding that ask A2's producer will
  replace.

## Files changed

- `packages/md/src/model/code-facts.ts` (new: the contract and the registry)
- `packages/md/src/conditions/resolve-at-their-lines.ts` (new)
- `packages/md/src/builders/mentions.ts`
- `packages/md/src/index.ts`
- `packages/md/tests/conditions/resolve-at-their-lines.test.ts` (new)
- `packages/md/tests/builders/mentions-code-facts.test.ts` (new: emptiness, coverage, precedence)
- `examples/md/a-code-reference-resolves-at-its-lines.test.ts` (new)
- `examples/cross-dialect.md-ts.test.ts`
- `scripts/check-nonvacuity.mjs`
- `scripts/vacuity-matrix.mjs`
- `docs/markdown.md`
- `packages/md/README.md`
- `.changeset/`

## Test inventory

Each finding is asserted by its cause, a message fragment, never by rule id and severity alone.

- [ ] Each class of Phase 3, one test each, through the public root.
- [ ] Each finding of Phase 2. Empty facts are reported once over zero references and once beside
      some, and outrank `.expectEmpty()`.
- [ ] The precedence: empty facts alone, then "none covered" in place of the per-file findings,
      then a covered file with no names.
- [ ] Broken, ambiguous and stale pointers under this rule's id. These are unit tests, as
      [proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md)'s fourth review asked.
- [ ] A rename reported under both ids when both rules run, each with its own remedy, and twice
      under one id when both conditions are chained in one rule. Both are pinned, and the README
      says so.
- [ ] Every fixture of Phase 4.
- [ ] The reconciliation: over this repository, with facts hand-built from
      `scripts/measure-code-reference-names.mjs`'s own AST read and the doc span taken from the
      attached comment only, the condition's counts per class equal the instrument's. Every
      difference is listed as a count and a reason in this plan's ledger.
- [ ] Eight `check:nonvacuity` rows against `check:examples`. Each sabotages the built `dist` and
      asserts a named test by its cause:
  - a drifted reference ("declared at line N");
  - text-only ("only in a comment or a string");
  - the doc-comment clause widened to the whole declaration ("inside `X`'s body");
  - the coverage check emptied ("not in the code facts' coverage");
  - facts that loaded nothing, once under `.expectEmpty()`, plus a build that always merges;
  - the range rule widened to any line;
  - "none covered" emptied;
  - the `doc`-span refusal removed.
- [ ] The sabotage matrix, in a worktree with its own install, one mutant at a time.

## Review, 2026-11-14

Reviewed as a Draft by the architect, enforcement, method and product lenses, at 9a7a16ad. All four
held it; no build should start from this text.

- **Criticals:**
  - stale code facts pass drift green; the fix is to require the name as a token on the cited line
    (enforcement);
  - the contract has no user until a producer exists, and no adopter can build it from what is
    documented: "use" is undefined, and there is no guide and no non-TypeScript test (product);
  - the plan points at the proposal instead of copying it (method);
  - its reconciliation cannot be met against the instrument (method).
- **Important, across the lenses:**
  - the emptiness helper already exists twice (`withEmptySource` in crossvalidate, and
    `correspondence.ts`), and it drops the `undecided` count. Done by
    [plan 0652](./completed/0652-the-empty-source-helper-moves-into-the-kernel.md) (one owner,
    `withSourceEmpty`); the merge's own loss is
    [bug 0653](../bugs/0653-the-merge-drops-the-undecided-count.md);
  - several checks belong in the condition, not the builder;
  - facts read from JSON need a runtime shape check ([ADR-015](../../adr/015-the-kernel-extends-resolution-never-execution.md));
  - per-file findings need a place;
  - stale pointers need a class;
  - the dropped row 12 and the leave-out residual need dispositions;
  - the figures are stale (117, 58 and 288 at HEAD);
  - the citation of `MentionRuleBuilder.collectViolations` has drifted from line 141 to 146;
  - the file names use the old condition name;
  - the effort is understated.

Where the producer lives was decided by
[spike 0651](../spikes/0651-where-the-typescript-code-facts-come-from.md): eess-ts walks and
crossvalidate binds. That spike also measured the reconciliation this plan could not do. The rewrite
follows A2's plan and folds in every finding above.

## Out of scope

- Ask A2, the TypeScript producer. Its home is [proposal 021](../proposals/021-a-code-reference-points-at-the-code-it-names.md)'s open question 1; an eess-ts home
  needs an ADR first.
- This repository's wiring (`check:code-references`), its severity, its migration and the warning's
  exit, which belong to the plan that brings A2's facts.
- Partial coverage, where a producer knows only some kinds of fact for a file.
- Ask C's fix, and the per-group source offsets it needs.
