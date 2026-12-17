# Bug 0749: the view walks `</` as one token under ts-morph 28, which has two

## Status

- **State:** Draft — measured on 1.0.3; no red test.
- **Severity:** Low — only a rule that reads the tokens of a JSX closing tag sees it: a search for
  `SlashToken`, or a count of a file's descendants.
- **Origin:** self-found · the suite of
  [bug 0743](./fixed/0743-a-types-compilertype-answers-undefined-for-its-flags.md) on ts-morph 28
- **Reported:** 2026-12-16

## Symptom

With ts-morph 28 (TypeScript 6.0) installed, the native view's `getDescendants()` of
`const a = <div></div>` holds a `LessThanSlashToken` in the closing tag. ts-morph 28's own holds a
`LessThanToken` and a `SlashToken`. With ts-morph 27 (TypeScript 5.9) the two agree.

## Reproduction

The same file read by ts-morph 27's and 28's own `Project`, the kinds of `getDescendants()` beside the
view's. Other forms the two TypeScripts walk otherwise were not looked for.

## Root cause

The engine rebuilds the walk of TypeScript 5.9, the one its recorded cases hold, whichever ts-morph the
project installs.

## Fix

Not built. To decide: follow the installed ts-morph's walk, or say in the guide that the view's is 5.9's.

## Verification

- [ ] The forms the two walk otherwise, listed over the recorded files.
- [ ] Red test written first.
- [ ] `npm run validate` green.

Deferred: none
