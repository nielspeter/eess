# Bug 1242: `.expect_empty()` over a folder that is not there is silent in eess-py, and `.expectEmpty()` is red in eess-ts

## Status

- **State:** Draft. Reproduced on eess-py 1.1.2 (`eess` 1.2.0, `eess-binding` 1.4.0, from PyPI, Python 3.13) and on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24). **It needs a decision, not a fix alone:** each dialect does what its own record says, and the two records contradict each other.
- **Severity:** Medium. In eess-py a rule that names a misspelt folder and ends in `.expect_empty()` passes for ever. It takes an author who declares emptiness, and the guide states the limit for a rule of absence (`docs/python.md:563`).
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`app/legacy/old.py` imports `app.infra.db`, and the rule's folder is misspelt:

| the rule                                                                  | eess-py                                                                     | eess-ts, the same rule                            |
| ------------------------------------------------------------------------- | --------------------------------------------------------------------------- | ------------------------------------------------- |
| `reside_in("app/lgeacy/**").should().not_import(files("app/infra/**"))`   | red: "matches no file: … a segment is misspelt, or names what is not there" | red: "can never match anything in this project"   |
| the same, and `.expect_empty()`                                           | **green, and nothing is said**                                              | **red, the same finding**; "cannot be suppressed" |
| `reside_in("app/lgeacy/**").should().not_exist()`                         | green                                                                       | green                                             |
| `reside_in("app/legacy/**")` … `.expect_empty()`, the folder's right name | red: "declared `.expect_empty()` but examined 2 unit(s)"                    | the same                                          |

## Root cause

Two decisions, each written down:

- **eess-py:** "`.expectEmpty()` declares a selector that matches nothing, as in the family" and "a segment misspelt reads the same as a folder
  that is gone, in eess-ts as here" ([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), the notes of its tasks 35 and 94). `not_exist()` and `.expect_empty()` are one question there.
- **eess-ts:** `.expectEmpty()` "was never exempt from the dead-selector diagnosis" (`docs/migrating-to-0.10.md:61`), measured in
  [bug 0348](./fixed/0348-a-glob-naming-segments-above-the-tsconfig-root-still-dies-under-a-dot-directory.md) and named in
  [bug 0355](./fixed/0355-a-cardinality-rule-cannot-tell-none-exist-from-my-selector-broke.md)'s scope: only `notExist()` may select nothing because
  the folder is gone (`native/crates/eess-ts-native/src/eval/judge.rs:747` asks before the declaration is read).

So "as in the family" holds for `notExist()` and does not hold for eess-ts's `.expectEmpty()`. The kernel's own terminal lets the
declaration stand, and eess-py ends its rules there. What the other dialects answer was not run.

## Fix

Not decided. The two ways, for one meaning in the family:

- **eess-ts's reading for all:** `.expect_empty()` says "the folder is there and holds none of these", and a folder that is not there is a
  finding; "the folder stays gone" is `not_exist()`'s to say. It makes some green rules of eess-py's red, and the guide's sentence "`.expect_empty()` says the same with no condition"
  (`docs/python.md:561`) false.
- **eess-py's reading for all:** the declaration covers a folder that is gone. Then eess-ts loses a finding, and a green run ought to say which
  glob matched nothing ([bug 1044](./1044-a-green-rule-of-absence-over-a-dead-glob-says-nothing-to-a-person.md)).

The first keeps the stricter answer, and [ADR-018](../../adr/018-a-string-that-names-code-is-resolved-or-the-rule-says-why-not.md) (Proposed)
would be its home.

## Verification

- [ ] The decision is written down, and [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s "as in the family" is answered there.
- [ ] Red test written first in the dialect that changes, through `rule.check()`: the second row of the table.
- [ ] `docs/python.md` and the docstrings of `expect_empty()` say what it does of a folder that is not there.

Deferred: none
