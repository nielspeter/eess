# Proposal 031 — md: a document's sections come in a given order, each once

**State:** Draft — split out of [proposal 029](./029-md-six-blocks-an-adopters-record-checks-wrote-by-hand.md)
(its ask A) on 2026-12-02, reshaped by that review; not yet reviewed on its own.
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
- The kernel's `beUniqueBy` (`packages/core/src/unique-by.ts:54`) is wired onto `docs()`
  (`packages/md/src/builders/docs.ts:129`) and not onto `sections()`.

## Proposed API

Two primitives on `sections()`, each composing with `not`/`and`/`or` and `.select()`, in place of 029's
compound `docs().haveSectionsInOrder(…, { closed })` (which composed with nothing, and whose `have…`
name read as a presence check on `docs()`):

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
  (`packages/md/src/model/sections.ts:194`). Without this, a rule whose every name is misspelled passes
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
