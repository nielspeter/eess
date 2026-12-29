# Bug 1143: strictBoundaries makes a glob of a folder's name and misreads it

## Status

- **State:** Fixed — 2026-12-29, on the branch `fix-eess-ts-misread-globs-in-slices-and-presets`. Reproduced on `@nielspeter/eess-ts` 1.0.7 as released and on the branch of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md); the test red on that branch's engine, green with the fix.
- **Severity:** Medium — a red with no way out, in released code. `strictBoundaries({ folders: 'src/app/*' })` over a Next.js App Router project fails for every route group, and the finding tells its user to rewrite a glob the preset wrote. The only way out is to turn the rule off. No pass is lost by it: `no-cross-boundary` was red for each such folder on 1.0.7.
- **Origin:** review · the enforcement review of pull request 519, 2026-12-29, its finding 2
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

## Symptom

`strictBoundaries(p, { folders: 'src/app/*', shared: ['src/lib/**'] })` over a project with `src/app/(shop)`, `src/app/(staff)`,
`src/app/[...rest]` and `src/app/{a,b}`:

- 1.0.7: one configuration finding of `preset/boundaries/no-cross-boundary` for each of them, "This rule's selector reside in
  folder matching "/…/src/app/(staff)/\*\*" can never match anything in this project".
- With [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s fix, one more for each, of `preset/boundaries/shared-isolation`, which was green and could not
  fail for those folders. That finding is true, and has no place to be acted on: `folders` takes a pattern of folders.
- `[slug]` is misread the other way: `/…/[slug]/**` also matches `src/app/s`, so that boundary held another's files.

## Root cause

The preset finds the real folders that `folders` matches and writes `${dir}/**` for each, in the TypeScript
(`packages/ts/src/presets/boundaries.ts`) and in the engine's own expansion of the preset
(`native/crates/eess-ts-native/src/presets.rs`). A folder's name is no glob.

## Fix

Each folder found is written as a glob that names it alone (`as_glob`, `native/crates/eess-ts-native/src/misread.rs`), where
the engine reads the project for both: `boundary_discovery` (`native/crates/eess-ts-native/src/called/models.rs`), which the
TypeScript asks, and the expansion. All four rules made of a folder take it from there: `no-cycles`, `no-cross-boundary`,
`shared-isolation`, `test-isolation`. A name with no character that a glob reads as syntax is written as before, `@scope` and
`+page` among them, so no other project's findings change a letter.

No other preset or builder makes a glob of a real name: the engine and the packages were searched for each glob made of a
value ([bug 1142](./1142-a-slice-or-layer-whose-glob-misreads-a-folders-name-is-empty-and-says-nothing.md)'s table names the one that writes it into a file instead).

## Verification

- [x] Red test written first, through the preset: `packages/ts/tests/presets/boundaries-over-folders-named-like-globs.test.ts`; both cases red on the engine of [bug 1118](./1118-a-conditions-glob-with-an-unescaped-parenthesis-passes-over-the-import-it-forbids.md)'s branch, green with the fix: no finding of a glob the preset wrote, and the import from one route group into another is found.
- [x] A folder's name written as a glob matches that folder and not what the name alone would: `a_path_from_the_disk_is_written_as_a_glob_that_names_it_alone`.
- [x] No recorded case of the preset moves.

Deferred: none
