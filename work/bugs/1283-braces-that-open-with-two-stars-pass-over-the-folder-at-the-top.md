# Bug 1283: braces that open with `**/` pass over the folder at the top, in every dialect but eess-ts

## Status

- **State:** Draft. Reproduced through the public doors on the published eess-py 1.1.3, `@nielspeter/eess-md` 1.1.1, `@nielspeter/eess-gherkin` 1.1.1 and `@nielspeter/eess-crossvalidate` 1.1.3. No red test is written.
- **Severity:** High. **A false green**, in released code, and silent: with `tests/` at the project's root and `src/tests/` below it, a rule over `{**/tests/**,**/migrations/**}` judges `src/tests/` alone.
- **Origin:** self-found, measuring [bug 1225](./fixed/1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md), which is the same in eess-ts and mended there
- **Reported:** 2026-12-31

## Symptom

eess-py, over `tests/top.py`, `src/tests/in_src.py` and `migrations/m.py`, each of which imports `json`: `e.modules(p).that().reside_in(…).should().not_import(e.modules_named("json"))`.

| the glob                         | what it judges                        |
| -------------------------------- | ------------------------------------- |
| `**/tests/**`                    | `tests/top.py`, `src/tests/in_src.py` |
| `{**/tests/**,**/migrations/**}` | **`src/tests/in_src.py` alone**       |
| `{**/tests,**/migrations}/**`    | **`src/tests/in_src.py` alone**       |

The same in eess-md (`resideInFolder`, and `roots`, `frozen` and `ignore` of `corpus()`: a folder `plans/` that `ignore: ['{**/plans/**,**/bugs/**}']` names is read), in eess-gherkin (`roots`, `resideInFeatureFile`) and in `files()` of eess-crossvalidate. eess-ts has it in one place that [bug 1225](./fixed/1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md) did not reach: `resolvers(p, '{**/resolvers/**,**/old/**}')` passes over a folder `resolvers/` directly beside the `tsconfig.json`, and `'**/resolvers/**'` does not (measured on 1.4.0). `schema()` reads its glob by the same reader; it was not run.

Where the only such folder is at the top, eess-py and eess-md say that the glob matches nothing; where there is another below, they say nothing.

**What to write today:** the shared part outside the braces, `**/{tests,migrations}/**`, or two globs.

## Root cause

picomatch, which the kernel's `Glob` follows, reads `**/` as "no folder or more" only where it begins the glob or follows a `/`. After `{` or `,` it asks for at least one folder. [Bug 1241](./fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md)'s question does not find it, for each half is asked there by itself, and by itself it matches.

## Fix

Not decided. [Bug 1225](./fixed/1225-a-glob-that-begins-with-a-brace-is-read-as-a-path-from-the-project-whatever-is-in-it.md) decided it for the path globs of eess-ts: a glob with braces finds what each glob that they make finds by itself, and what it found as written. `globs_of_braces()` of the kernel's `glob_syntax.rs` writes them out, and `Glob::negatable`, by which each of these doors reads its glob, can ask it. It is a decision of its own, since each answer that changes is stock's in eess-md and eess-gherkin, and one meaning of a brace for the whole family is an ADR's.

## Verification

- [ ] The rules at hand are counted.
- [ ] A red test written first, through the public door of each package.

Deferred: none
