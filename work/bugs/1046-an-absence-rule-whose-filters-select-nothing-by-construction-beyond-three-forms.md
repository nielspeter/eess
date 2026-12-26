# Bug 1046: an absence rule whose filters select nothing by construction, beyond three forms

## Status

- **State:** Draft
- **Severity:** Medium. A false green: the rule's path filters can select no file whatever the project holds, so the rule of absence passes with `declaredEmpty` and can never fail. It needs filters that contradict each other in a way the three forms below do not show.
- **Origin:** review · the second look of the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its N1 and N2
- **Reported:** 2026-12-26

## Symptom

eess-py fails a rule of absence whose exclusion leaves out all it selects in three forms, decided from the texts alone: the
exclusion is `**`; it is a selecting glob's own text; or it is `P/**` for a path `P` written out that a selecting glob's text
begins with. Each of these selects nothing by construction too, and is green, with and without a handler planted:

| the filters                                                      | why nothing is selected                                                                                                 |
| ---------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `reside_in("app/**").reside_in("tests/**")`                      | two selectors under different folders                                                                                   |
| `reside_in("app/domain/*.py").do_not_reside_in("app/domain/*")`  | the exclusion's last name covers the selector's                                                                         |
| `reside_in("app/domain/**").do_not_reside_in("app/domain/**/*")` | the same files by another text                                                                                          |
| `reside_in("app/domain/**").do_not_reside_in("{app,b}/**")`      | the folder among alternatives                                                                                           |
| `reside_in("*/clean/**").do_not_reside_in("*/**")`               | a folder left out by a wildcard (recorded, green, in `cases/py-rules/absence`)                                          |
| `reside_in("app/domain/**")` under `project(ignore=["app/**"])`  | the project's `ignore` covers the selection; a glob at fault says so only where it matches no kept file for that reason |

## Root cause

Whether one glob covers another is not decided by eess-py. Its first build asked two probe files of names no project has,
which could not tell "all" from "all but": it failed `do_not_reside_in("app/**/!(conftest).py")`, `[^_]*`, `!(tests)/**` and
an alternative of depths, each a rule that can fail, with an unsuppressable finding whose sentence was false of them, and
missed the same text written twice behind a wildcard. The second build asks the three forms and nothing else
(`globs::covers`, and `leaves_out_all` in the evaluator), so that it never says "all" of what it cannot show.

## Fix

Not designed. Either a containment of globs that is sound (it may answer "not known", and then says nothing), written once
in the kernel for eess-md's scopes too, or more forms of the texts, each with a rule that pins the "all but" beside it.

## Verification

- [ ] Each row above is a selector at fault of a rule of absence, and the five "all but" rules of `cases/py-rules/absence` stay green with nothing planted and find what is planted.
