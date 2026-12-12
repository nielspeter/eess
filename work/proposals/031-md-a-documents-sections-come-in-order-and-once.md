# Proposal 031 — md: a document's sections come in a given order, each once

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md) (its ask A) on 2026-12-02; reviewed the same day (Ship with changes); [plan 0683](../plans/0683-md-a-documents-sections-come-in-order-and-once.md) implements it.
**Priority:** Low — no false green today; a caller who wants it writes a `satisfy()` over
`doc.sections`. It is the first adopter request for [proposal 017](./017-md-blocks-to-check-a-documents-shape.md)'s
block 15, which 017 held because no adopter had asked (its decision 7).
**Origin:** inbound · consuming project, 2026-12-02 (through [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)).
**Affects:** `@nielspeter/eess-md` (`sections()`).

## Problem

A record template fixes the order of its sections. eess-md can say a section is present
(`haveSection`) and that no other section exists (an absence rule over `sections()`), but not that the
sections come in order, or that one is not written twice. Callers write that by hand over
`doc.sections`, and the adopter wrote it twice.

## Evidence

Measured 2026-12-02 on `main` with `corpusFromText`, on a document with depth-2 sections `Context`,
`Decision`, `Extra`, `Context`:

- `sections(c).that().areAtDepth(2).and().satisfy(not(sectionsNamed(/^(?:Context|Decision)$/))).should().notExist()`
  reports `docs/a.md:11 should not exist`, so "no other section" already works.
- Nothing reports the repeated `Context` at line 15, or any order.
- The kernel's `beUniqueBy` (`packages/core/src/unique-by.ts` line 54 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-kernel-native/src/unique_by.rs`)) is wired onto `docs()`
  (`packages/md/src/builders/docs.ts` line 129 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/docs_rule.rs`)) and not onto `sections()`.

## Proposed API

Two primitives on `sections()`, each composing with `not`/`and`/`or` and `.select()`, in place of 029's
compound `docs().haveSectionsInOrder(…, { closed })` (which composed with nothing, and whose `have…`
name read as a presence check on `docs()`):

> **Corrected in review, 2026-12-02:** both are conditions, so neither composes with `not`/`and`/`or` or `.select()`, which take predicates; and the order rule is stated two ways ("comes after" above, "comes before" in Acceptance criteria). See the Review; [plan 0683](../plans/0683-md-a-documents-sections-come-in-order-and-once.md) states one reading.

```ts
// each heading once per document: the kernel's condition, wired onto sections()
sections(c)
  .that()
  .areAtDepth(2)
  .should()
  .beUniqueBy((s) => s.name, 'heading', { per: 'document' })

// order: a section that comes after one it must follow is a finding at its own line
sections(c).that().areAtDepth(2).should().beInOrder(['Context', 'Decision', 'Consequences'])
```

> **Corrected in review, 2026-12-02:** `per` does not fit the kernel: every published `beUniqueBy` is `(key, what)`, and the grouping is carried in the key (see the Review and [plan 0683](../plans/0683-md-a-documents-sections-come-in-order-and-once.md)).

A missing section stays `haveSection`'s finding; neither primitive asserts presence.

## Alternatives considered

- **029's compound condition on `docs()`.** Rejected by the review: it fixes a template inside one
  call, cannot be composed, and its unit (documents) made its own zero-examined criterion impossible.
- **A documented recipe.** [Proposal 017](./017-md-blocks-to-check-a-documents-shape.md) floated one; the examples gate forbids
  hand-built predicates, so a recipe cannot be the shipped answer.

## Acceptance criteria

- **A dead or near-miss name is this rule's own finding.** `beInOrder(['Contex', 'Decison'])` over a
  corpus where no section carries either name must red, naming the names that match nothing, and a
  name off by case or spacing must be reported as that near miss, as `haveSection` reports one
  (`packages/md/src/model/sections.ts` line 194 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/model.rs`)). Without this, a rule whose every name is misspelled passes
  on every document (the review's critical finding).
- A section that comes before one it must follow reds at its own line, naming both.
- A heading written twice at the selected depth reds at both lines; the same name at a different
  depth, or in different documents, does not.
- At most once is per document by default. In this repository depth 3 repeats legitimately (17
  repeated depth-3 headings across 713 documents, measured by [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)'s enforcement review) and
  depth 2 does not, so the examples and docs
  use depth 2.
- Non-vacuity: a fixture-tier row per primitive with a sabotage that drops the comparison, red on the
  out-of-order and repeated fixtures; tier 1.

## Open questions

1. **Where block 15 is decided:** here, with 017's row pointing to this proposal, or inside 017.
2. Whether `beUniqueBy` on `sections()` needs a `per: 'document'` option, or the key carries the
   document (`(s) => s.doc.relPath + '#' + s.name`) as on `docs()` today.

## Scope

In: order and uniqueness among a document's sections. Out: presence (`haveSection`), a closed set (an
absence rule already says it), and any shipped template.

## Review — 2026-12-02

**Ruling: Ship with changes**

Reviewed by the architect, product and enforcement lenses; all three recommend this ruling. The shape
holds: two primitives on `sections()`, uniqueness wired on the kernel's existing condition, order in
eess-md, and neither fixes a document's shape ([ADR-022](../../adr/022-eess-mds-root-fixes-no-documents-shape.md): both read only the names the caller passes).
Worth building: an order check written by hand today as a `satisfy()` condition stays green when every
name is misspelled (measured), which is the reason to ship it rather than a recipe.

**Corrections to this record.**

- "each composing with `not`/`and`/`or` and `.select()`" is false: both are conditions, and the kernel's
  combinators take predicates (`packages/core/src/combinators.ts:35-37`); measured, `not()` around one
  throws.
- The order rule is stated two ways: "comes after one it must follow" (Proposed API) and "comes before one
  it must follow" (Acceptance criteria). They blame different headings for one fault.
- `beUniqueBy(…, { per: 'document' })` does not fit the kernel: there is no `beUniqueBy` in the kernel,
  only `uniqueByCondition(opts)`, and every published method is `beUniqueBy(key, what)`; the proposal also
  gives three different defaults (example, criterion, open question 2).
- "17 repeated depth-3 headings" reproduces (now over 720 documents), but every one is under a different
  parent section; and depth 2 is not clean outside the measured folders (package CHANGELOGs repeat
  `### Minor Changes`; a shipped example's clean fixture repeats `## Relations`).

**Critical.**

1. **A rule that compares nothing still passes.** Criterion 1 calls a name dead only when no section in
   the corpus carries it. Measured on a stand-in built to the letter: names that exist at depth 3 with the
   rule selecting depth 2, on an out-of-order document, are green with 0 pairs compared; so is a corpus
   where no document holds two listed names. A name is dead when no _selected_ section carries it, and a
   rule that compared no pair is its own unsuppressable finding (the family's "selected N, judged none":
   `packages/md/src/conditions/agree-with-path.ts` lines 194-218 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/agree_rule.rs`)).

**Important.**

- **Compare siblings, not documents,** for both primitives (same document, same `sectionPath`). Measured:
  repeats within a document at depth 3 are 24 and among siblings 0; a document of phases each holding
  `Files changed` then `Tests` would red every phase after the first under document-wide order.
- **Drop `per`:** wire `beUniqueBy(key, what)` exactly as `docs()` does and carry the grouping in the key,
  joined with `\0` (a path and a heading can both hold `#`).
- **Reuse, don't copy:** register the names through `declaresSections` for the near-miss finding, and
  lift the post-run agreement route from `DocsRuleBuilder` to `CorpusRuleBuilder` rather than duplicating
  it.
- **The order finding** reports the sections outside one longest in-order run; it states that unlisted
  headings are ignored, that a list of fewer than two or with a repeat is refused, whether entries may be
  `RegExp`, and that a repeated heading is a duplicate finding only, not also an order one.
- **Unsuppressable:** a dead name and "judged none" are findings about the rule, so they bypass filters;
  the reused near-miss findings do not today (measured: a `.warn()` rule with dead names exits 0).
- **Non-vacuity:** one row per mechanism (dead name, near miss, judged none, the order comparison, the
  `sectionPath` in the key), each sabotage turning a violating fixture green rather than "red on the
  fixtures".
- **Heading markup:** `## <a id></a>Context` and `` ## `Context` `` are read with their markup and are not
  near misses, so a repeat passes; shared with `areNamed` and `haveSection`, it belongs in its own bug.

**Dogfooding.** `Decision` < `Consequences` < `Enforcement` holds in all 24 ADRs, with pairs compared in
each, so this repository could gate it; measure the added time first, since `check:corpus` runs about
140 times in nonvacuity.

**Minor.** Name the example to extend (`examples/md/a-decision-holds-what-it-should.test.ts`) and the docs
owed; a release line; the uniqueness message names the heading; record the Evidence probes. Open question
1 has an answer the lenses agree on: decide block 15 here, since 017's row already points to this one.

**Praise.** The two-primitive reshape; presence left to `haveSection`; the dead-name criterion named the
right failure even where its scope was wrong.
