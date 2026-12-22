# Bug 0741: a linked ts-morph is loaded by its name, not from its folder

## Status

- **State:** Draft — measured while fixing
  [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md);
  no red test.
- **Severity:** Low — only `project()._project` (`@internal`) or a file the engine builds no view of, and
  only where `node_modules/ts-morph` is a link to a folder of another name.
- **Origin:** self-found · [bug 0736](./fixed/0736-a-rule-file-whose-ts-morph-differs-from-its-projects-is-answered-in-the-projects-numbering.md)
- **Reported:** 2026-12-16

## Symptom

`adopterTsMorph()` (`packages/ts/src/native-typescript.ts`) finds the ts-morph a project resolves by its
real folder, then loads it by asking for `ts-morph` from inside that folder. Where the folder is not
itself called `ts-morph`, Node looks for the name further up and loads another ts-morph, or none.

## Reproduction

`packages/x/node_modules/ts-morph` a link to `node_modules/ts-morph-28` (an npm alias of 28), with
ts-morph 27 installed at `node_modules/ts-morph` beside it: `project('packages/x/tsconfig.json')._project`
is made by 27, while its tsconfig's numbering is read from 28.

## Root cause

The folder is found by its link and the module by its name: two resolutions, where one was meant.

## Fix

Load the folder found (`createRequire(manifest)(dir)`), not the name.

## Verification

- [ ] Red test written first: the layout above, the project made by the ts-morph it links.
- [ ] `npm run validate` green.

Deferred: none
