# Bug 1245: `tsc` accepts a condition where a filter belongs, and a filter where a condition belongs, which the decision on the builder says it refuses

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24), `tsc --strict`. **It needs a decision:** the types, or the ADR.
- **Severity:** Low. Every such rule is red when it runs, so nothing passes. What is lost is the editor's help and an error before the run.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

[ADR-003](../../adr/003-fluent-builder-dsl.md) decides it: "Be type-safe — invalid rule chains should fail at compile time, not runtime"
(`adr/003-fluent-builder-dsl.md:16`), and "Each transition returns a different builder type, so the IDE only shows valid next methods"
(`adr/003-fluent-builder-dsl.md:54`), with `.that().check()` and a predicate after `.should()` as errors of TypeScript's. It is not so. Each of these
passes `tsc` (exit 0):

| the chain                                                          | `eess-ts check`                                                                                                                 |
| ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------- |
| `modules(p).that().resideInFolder(…).and().notImportFrom(…)`       | red: "this rule never reached `.should()`, so it asserts nothing"                                                               |
| `functions(p).should().areAsync()`                                 | red: "“are async” is a predicate, which filters subjects rather than asserting anything about them. Move it before `.should()`" |
| `functions(p).that().notContain(call('eval')).should().notExist()` | red: "rule-kind-not-ported: predicate `notContain` is not ported. No JavaScript engine answers in its place."                   |
| `functions(p).notExist()`, with no `.should()`                     | red: "rule-kind-not-ported: predicate `notExist` is not ported …"                                                               |

The last two tell the author that eess lacks a feature, where the word stands in the wrong place. That half is
[bug 0784](./0784-a-rule-written-wrong-is-refused-as-not-ported.md)'s, and is noted there.

eess-py has the types [ADR-003](../../adr/003-fluent-builder-dsl.md) describes: `FunctionsFilters`, `FunctionsConditions` and `FunctionsRule` are three classes
(`packages/py/src/eess_py/_builder.py:90`), so mypy and pyright refuse each of the four, and Python itself raises an `AttributeError` at the line.

## Root cause

One class holds the filters and the conditions of a subject, and every transition returns `this`
(`that(): this`, `packages/ts/src/core/rule-builder.ts:64`; `should(): this`, `packages/ts/src/core/rule-builder.ts:83`). The phase is a field, read at the
run. [ADR-003](../../adr/003-fluent-builder-dsl.md)'s Enforcement table has no row for the claim, so nothing said that it is not kept.

Searched for a decision to have one class and one type: none in `adr/`, `work/` or `docs/`. The comments in `rule-builder.ts` say that
`.should().that()` "legally returns to the predicate phase", and that the messages at the run were chosen for a chain the types let through.

## Fix

Not decided. Three ways:

- **The types follow the ADR:** `.that()` and `.should()` return interfaces that hold the filters or the conditions of the one class; no code at
  the run changes. A chain that holds a rule in a variable of the class's own type, `.should().that()`, and a dual word such as `resideInFolder`
  are what may break, so it is a major version's, tried on the projects at hand first;
- **the ADR follows the types:** its two sentences are amended to say that the run refuses, with a row that cites the tests which hold that;
- the second now and the first with the next major version.

## Verification

- [ ] The decision is written in [ADR-003](../../adr/003-fluent-builder-dsl.md), with a row in its Enforcement table for what is kept.
- [ ] If the types change: a type-level test that each of the four chains does not compile, red first, and the projects at hand compile.

Deferred: none
