# Bug 1289: the first example of eess-mermaid's README is refused when it runs, and so are two others

## Status

- **State:** Fixed.
- **Severity:** Medium. Each fails on its first run and passes nothing. But a README is the package's page on npm, so its first example is the first thing that an adopter runs.
- **Origin:** self-found, 2026-12-31: a test of eess-mermaid's rules was written after the example of its README
- **Reported:** 2026-12-31

## Symptom

`packages/mermaid/README.md` and `docs/mermaid.md` began with

```ts
// every class marked <<repository>> must be named ...Repository
classes(d).that().haveStereotype('repository').should().haveNameEndingWith('Repository').check()
```

```
  Rule 'that have stereotype <<repository>> and have name ending with 'Repository'' selects subjects but asserts nothing about them, so it cannot fail and certifies nothing.
```

`haveNameEndingWith` is a filter in eess-mermaid and nothing else, and it compiles after `.should()` ([bug 1245](../1245-tsc-accepts-a-condition-where-a-filter-belongs-which-the-builders-decision-says-it-refuses.md)). In eess-ts it is both.

So each example in TypeScript that makes a rule in the root `README.md`, `packages/*/README.md`, `docs/getting-started.md` and `docs/mermaid.md`, and the first of `docs/markdown.md` and `docs/crossvalidate.md`, was run once by hand over a small project that has what it needs: 47 blocks, one of them a piece with `{ ... }` in it, which cannot run. `describe` and `it` were stand-ins that call what they are given. The Python ones that no test runs as well: those of `packages/py/README.md`, and the pages that the other four packages have on PyPI, which are the `readme` of their `pyproject.toml`.

| page                                            | what was wrong                                                                                                                                                                                                                            |
| ----------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `packages/mermaid/README.md`, `docs/mermaid.md` | the rule above                                                                                                                                                                                                                            |
| `packages/md/README.md`, `docs/markdown.md`     | the first example freezes `**/completed/**` and `**/archived/**`. A `frozen` glob that marks no document is refused ([bug 0499](./0499-corpus-does-not-check-its-frozen-globs.md)), so it is refused wherever `docs/` has no such folders |
| `packages/md/README.md`                         | the example that binds a table to the packages compares it with an empty list                                                                                                                                                             |
| `packages/ts/README.md`                         | the first example has no import and no `p`; and the report under it, "what an agent sees", is not in the form that a run gives, nor is the element it names                                                                               |
| `docs/getting-started.md`                       | the report it shows has another rule's words, a line of code that such a finding does not show, and leaves out the sentence that says what is wrong                                                                                       |

The Python ones all ran.

## Root cause

`npm run check:docs-code` compiles an example and does not run it, and [bug 1273](./1273-examples-of-the-guide-that-do-not-run.md) ran the pages of the guide and not the READMEs.

## Fix

The text.

- **eess-mermaid has no condition that says how a class is named**, so the example says the converse with the words there are: every class named `…Repository` is marked `<<repository>>`. A sentence under it says which words select and which assert. A condition for the name would be the twin `conditionHaveNameEndingWith` ([ADR-023](../../../adr/023-a-predicate-and-a-condition-that-share-a-word.md)). That is new API, and goes through a proposal.
- eess-md's first example names no frozen folder, and a sentence under it says how one is named.
- The two reports are what a run prints.

`packages/crossvalidate/tests/the-first-example-of-each-readme-runs.test.ts` runs the first example of each README over a project that keeps its rules, where it is green, and over one with each fault that it is there to find. eess-ts's report is held to the letter. `packages/crossvalidate/python/tests/test_first_examples.py` does it for the four pages on PyPI. eess-py's README has its own test. Both stand in eess-crossvalidate, the one package that has every dialect beside it.

**Not a gate for every example**, as [bug 1273](./1273-examples-of-the-guide-that-do-not-run.md) decided: the others were run once.

**Left.** `docs/cross-layer.md`, `docs/slices.md` and `docs/patterns.md` show a report each that no run prints, `Architecture Violation [arch/no-feature-cycles]` among them. They are not pages that are met first, and are not mended here.

## Verification

- [x] The test is red over the READMEs as they were, for eess-ts, eess-mermaid and eess-md (8 of its 14 cases), and green over them as they are.
- [x] The mended blocks were run again over a project with no frozen folder: eess-md's are green.
- [x] `docs/mermaid.md`'s rule file was run by `eess-mermaid check`, and eess-ts's quickstart (`init`, `check`, the probe that turns it red, and green again) by hand.
