# Bug 1147: a boundary named like a class takes a one-letter sibling's files

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released (from npm, TypeScript 5.9.3, Node 24), 2026-12-29; the same with the fix of [bug 1143](./fixed/1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md), which leaves it as it was on purpose. No red test written.
- **Severity:** Medium — a missed import and a red with no way out, in released code, over a pair of names that is rare: a dynamic route `[slug]` beside a folder of one letter of its name, `s`, `l`, `u` or `g`. The run is red, so nothing passes unseen; but the finding is about globs the preset wrote, and the import it hides is said by nothing.
- **Origin:** review · the enforcement review of pull request 521, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/app/[slug]/page.ts` imports `../s/page` on line 1 and `../about/page` on line 2.
`strictBoundaries(p, { folders: 'src/app/*' })` finds two things:

- `preset/boundaries/no-cycles`, of the rule's configuration: "assignedFrom(...) gives a file to more than one slice … "s"
  ("/src/app/s/**") matches 1 file that "[slug]" ("/src/app/[slug]/**") holds". The caller wrote neither glob.
- `preset/boundaries/no-cross-boundary`: the import of `about`. **The import of `s` is not found.**

## Root cause

The preset writes `/…/src/app/[slug]/**` for the folder `[slug]`. A glob reads a class with no range in it as its own text and
as the class, so it holds for `src/app/[slug]` and for `src/app/s` too: `s` is within the boundary `[slug]`, and an import
into it is an import of its own.

## Fix

Not built; the direction only. Write such a name escaped where, and only where, another folder that the preset found is
matched by it: `[slug]` beside `s`. Escaping it always was tried in [bug 1143](./fixed/1143-strict-boundaries-makes-a-glob-of-a-folders-name-and-misreads-it.md) and taken back: a finding's
identity holds its rule's words, so each accepted finding of a baseline over `[slug]` came back as new. Escaped only where a
sibling collides, that promise holds for every project where the boundary works today; where one collides the rule is red
already, by a finding no baseline can hold.

## Verification

- [ ] Red test written first, through the preset: over the folders above both imports are found and nothing is said of a glob; red today.
- [ ] The baseline that 1.0.7 wrote over `[slug]` with no such sibling (`packages/ts/tests/fixtures/folder-names/baseline-of-1.0.7.json`) still matches.
