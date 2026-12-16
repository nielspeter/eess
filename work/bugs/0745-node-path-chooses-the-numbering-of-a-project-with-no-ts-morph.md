# Bug 0745: `NODE_PATH` chooses the numbering of a project with no ts-morph

## Status

- **State:** Draft — measured on the second round of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md); no red
  test.
- **Severity:** Low — only for a project that resolves no ts-morph, in a tree where a tool's ts-morph is
  in pnpm's store, and for a value the two TypeScripts number otherwise.
- **Origin:** self-found · the architecture review of
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

For a project that resolves no ts-morph, eess-ts numbers its answers by the working directory's
([bug 0734](./fixed/0734-a-types-flags-are-numbered-by-the-checkers-typescript-not-the-adopters-ts-morph.md)),
else by the project's `typescript`. "The working directory's" is what `require` resolves from there, and
that includes `NODE_PATH`, which pnpm's command shims set to its store (`.pnpm/node_modules`). A
ts-morph no package of the repository declares then numbers the answers, and whether it does depends on
how the command was started.

## Reproduction

An application on TypeScript 6.0 that installs no ts-morph, a tools folder with ts-morph 28, and
`NODE_PATH` naming a folder with ts-morph 27. A rule reads `getFlags() & TypeFlags.Union` of a union:

| the rule                                                    | without `NODE_PATH` | with it, 1.0.3  | with it, as this branch leaves it |
| ----------------------------------------------------------- | ------------------- | --------------- | --------------------------------- |
| imports `TypeFlags` from ts-morph 28, by `.check()`         | right               | wrong, silently | refused                           |
| the same, by `eess-ts check`                                | right               | wrong, silently | refused                           |
| compares with the project's `typescript`'s own, no ts-morph | right               | wrong, silently | wrong, silently                   |

The first two are right rules refused; the third is a wrong answer left.

## Root cause

`adopterFor()` (`packages/ts/src/native-typescript.ts`) resolves from the working directory with
`createRequire`, which honours `NODE_PATH`. An `import` does not, so no rule file could import what it
finds.

## Fix

Not built. Resolve without `NODE_PATH`, as `import` does; or, where the project resolves no ts-morph,
number by the one the rule is known to compare with (`readers()` in `packages/ts/src/native-readers.ts`)
before the working directory's.

## Verification

- [ ] Red test written first: the table's three rows, right with and without `NODE_PATH`.
- [ ] `npm run validate` green.

Deferred: none
