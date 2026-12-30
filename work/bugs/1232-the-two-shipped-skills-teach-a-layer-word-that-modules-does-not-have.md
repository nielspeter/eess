# Bug 1232: the two shipped skills teach `modules(p)….notDependOn()`, which `modules()` does not have

## Status

- **State:** Draft
- **Severity:** Low — a rule written so does not compile, so no wrong green; an agent that follows the skill loses a round.
- **Origin:** met · 2026-12-30, by the author of [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md)
- **Reported:** 2026-12-30

## Symptom

`skills/eess-adr-author/SKILL.md:70` and `skills/eess-adr-validate/SKILL.md:104` give `modules(p).that().resideInFolder(…).should().notDependOn('src/infrastructure/**')`
as the form for a layer. `notDependOn()` is a word of `slices()` alone (`packages/ts/src/builders/slice-rule-builder.ts:222`), and it takes the names of slices, not a glob.

## Root cause

The two pages are prose: nothing compiles or runs the code in `skills/`, as `check:docs-code` does for `docs/`.

## Fix

Not built. `notImportFrom('src/infrastructure/**')` in both, and the code blocks of `skills/` under the gate that compiles the guide's.

## Verification

- [ ] Red first: the gate over `skills/` reports both places as they stand.

Deferred: none
