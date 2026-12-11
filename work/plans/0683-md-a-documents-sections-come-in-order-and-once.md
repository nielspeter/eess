# Plan 0683: md: a document's sections come in a given order, each once

## Status

- **State:** Draft — the design is the proposal's, with its review's conditions (Review, 2026-12-02) as
  the floor; not frozen.
- **Implements:** [proposal 031](../proposals/031-md-a-documents-sections-come-in-order-and-once.md)
- **Priority:** Low — no false green today; an order check written by hand as a `satisfy()` condition
  stays green when every name is misspelled (measured in the review), which is the reason to ship it.
- **Effort:** Small to medium. Two conditions on `sections()`, one lifted helper; an eess-md minor.
- **Created:** 2026-12-02
- **Accepted:** by the coordinator on the maintainer's delegation, 2026-12-02 ("you decide"), on a
  unanimous review; recorded so it can be overruled. This decides
  [proposal 017](../proposals/017-md-blocks-to-check-a-documents-shape.md)'s block 15 here.
- **Decided on the review, each overrulable:**
  - `sections().should().beUniqueBy(key, what)`, wired exactly as `docs()` wires the kernel's
    `uniqueByCondition` (`packages/md/src/builders/docs.ts` line 129 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/docs_rule.rs`)), with no extra option. The grouping is
    carried in the key; the docs show the sibling key,
    `(s) => [s.doc.relPath, ...s.sectionPath, s.name].join('\0')`.
  - `sections().should().beInOrder(names)`: compared within each sibling group (same document, same
    `sectionPath`), since phases that each hold the same subsections are legitimate (measured over `check:corpus`'s
    roots, `work/`, `adr/` and `docs/`: 1,176 depth-3 sections, 17 names repeated within a document, 24
    extra occurrences, 0 among siblings; [proposal 031](../proposals/031-md-a-documents-sections-come-in-order-and-once.md)'s "17" and its review's "24" are the same count in
    two units). Unlisted headings are ignored. Entries are plain
    strings; a list of fewer than two, or with a repeat, is refused at the call.
  - The order finding reports the sections outside one longest in-order run, each at its own line,
    naming the section it should follow. A repeated heading is `beUniqueBy`'s finding, not also an order
    one.
  - A listed name that no **selected** section carries is a finding naming it, and a rule that compared
    no pair is a finding ("selected N, judged none"); both are unsuppressable. Near misses come from
    registering the names with the existing section-name scan (`declaresSections`).
  - The post-run agreement route moves from `DocsRuleBuilder` to `CorpusRuleBuilder` rather than being
    copied.

## Problem

eess-md can say a section is present and that no other section exists, but not that sections come in a
given order or that one is not written twice. Callers write it over `doc.sections` by hand, and a
hand-written order check passes when its names are wrong.

## Phases

1. **`beUniqueBy` on `sections()`** and its docs, with the sibling key.
2. **`beInOrder`** with the dead-name, judged-none and near-miss findings, and the lifted agreement route.
3. **Dogfood.** This repository's ADRs hold `Decision` < `Consequences` < `Enforcement` in all 24 (measured
   in the review); add it to `check:corpus` only after measuring the time it adds, since `check:corpus`
   runs about 140 times in nonvacuity. It is added if it costs at most 1 s per `check:corpus` run (about 2.5 minutes of CI across the ~140
   nonvacuity runs); above that, the measured cost is recorded here and the phase is dropped on purpose.

## Files changed

- `packages/md/src/builders/sections.ts`, `packages/md/src/builders/corpus-rule-builder.ts`,
  `packages/md/src/builders/docs.ts`, a new `packages/md/src/conditions/in-order.ts`
- `packages/md/tests/builders/` (sections), `examples/md/a-decision-holds-what-it-should.test.ts` (extended)
- `docs/markdown.md` (the `sections()` method table), `packages/md/README.md`, a changeset for
  `@nielspeter/eess-md` (minor)
- `scripts/check-nonvacuity.mjs` (rows), `scripts/check-corpus.mjs` (phase 3, if measured acceptable)

## Test inventory

- a section before one it must follow reds at its own line, naming both; `B, C, D, A` blames only `A`;
- a heading repeated among siblings reds at both lines; the same name under different parents does not;
- a two-phase document whose phases each hold `Files changed` then `Tests` stays green;
- `beInOrder(['Contex', 'Decison'])` reds, naming both names, where no selected section carries them;
- names that exist only at depth 3 with the rule selecting depth 2 red as judged-none;
- `context` against `Context` is reported as a near miss;
- each finding about the rule survives `.warn()` and `.excluding()`.

Non-vacuity: one row per mechanism (the comparison, the dead name, judged-none, the near miss, the
`sectionPath` in the key), each sabotage turning its violating fixture green.

## Out of scope

Presence (`haveSection`); a closed set (an absence rule already says it); how a heading written with
markup is named ([bug 0681](../bugs/fixed/0681-a-heading-written-with-markup-is-named-with-its-markup.md)).

## Progress

- [ ] Phase 1: `beUniqueBy` on `sections()`.
- [ ] Phase 2: `beInOrder` and its findings.
- [ ] Phase 3: dogfood, or its measured cost recorded.
