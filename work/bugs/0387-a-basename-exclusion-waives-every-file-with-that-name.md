# Bug 0387: a basename exclusion waives every file with that name

## Status

- **State:** Draft — measured; no red test yet. _Filed 2026-10-05 as "a basename exclusion
  never matches" from a probe on the wrong condition (`notExist()`, whose `element` is
  `'SourceFile'`); adversarial review of [spike 0386](../spikes/0386-strings-that-name-code.md) measured the opposite on the condition the
  docs actually pair it with, and this record was rewritten the same day._
- **Severity:** High — **a waiver that reaches further than written.** `.excluding('index.ts')`
  meant for one entry point also waives every other `index.ts` in the project, now and in
  future, and nothing says so. Each extra file it reaches is a false green.
- **Origin:** [spike 0386](../spikes/0386-strings-that-name-code.md)'s research, corrected by its adversarial review.
- **Reported:** 2026-10-05
- **Placement (2026-10-20):** stays its own bug, with [spike 0386](../spikes/0386-strings-that-name-code.md). [plan 0346](../plans/0346-a-finding-is-identified-by-the-code-it-matched.md)'s Phase 2 keeps
  `element` as it is on purpose (`.excluding()` matches on it), so none of its children, [plans 0532](../plans/0532-a-baseline-entry-matches-only-the-file-it-was-written-for.md)
  to 0534, changes what an exclusion matches.

## Symptom

At the native cutover noDeadModules is eess-ts-native's (crates/eess-ts-native/src/eval.rs, about
line 1053, Cond::BeImported, element = basename) and a string exclusion matches element, file or
message by equality in eess-kernel-native (crates/eess-kernel-native/src/filters.rs `matches`, about
lines 44-60); packages/ts/src/conditions/reverse-dependency.ts no longer reports. docs/recipes.md
(about line 202) and the JSDoc at packages/ts/src/rules/hygiene.ts (about line 21) still teach the
basename form.

`docs/recipes.md:202` teaches `.excluding('index.ts', 'main.ts', 'config.ts', /\.d\.ts$/)`, and
the JSDoc example on `noDeadModules` (`packages/ts/src/rules/hygiene.ts:17`) teaches
`.excluding('index.ts', 'main.ts')`. `noDeadModules` reports a module's **basename** as its
`element` (`packages/ts/src/conditions/reverse-dependency.ts`), and a string exclusion matches
by equality against `element`, `file` or `message`.

Measured, four unimported files — `src/index.ts`, `src/main.ts`, `src/feature/index.ts`,
`src/orphan.ts` — under `modules(p).that().resideInFolder('**/src/**').should().satisfy(noDeadModules())`:
four violations; after `.excluding('index.ts', 'main.ts')`, only `src/orphan.ts` remains.
`src/feature/index.ts`, which nobody named, was waived too.

**Seen again, 2026-12-28, on `@nielspeter/eess-ts` 1.0.7** (an invented Next.js App Router project). A finding of a rule
over modules has the file's base name as its element, and `.excluding('OrderForm.tsx')` excused it where the path from
the project's root, which the guide shows, matched nothing
([bug 1120](./fixed/1120-the-guides-allow-list-example-excludes-by-a-path-that-matches-no-finding.md)). In such a project the
base names are `page.tsx` and `layout.tsx`, dozens of each: the one string that works there excuses every route's.

## Fix

Depends on the exclusions ruling [spike 0386](../spikes/0386-strings-that-name-code.md) prepares. A file waiver should identify a file —
a path resolved against the project — or a violation, not a name many files share. Until
then, the docs should teach the anchored form (`/\/src\/index\.ts$/`) or scoping in `.that()`.

## Verification

- [ ] a red test: the documented `.excluding('index.ts')` waives an unnamed `feature/index.ts`
- [ ] the docs and the JSDoc teach a form that waives only what it names
- [ ] `npm run validate` green.

Deferred: none.
