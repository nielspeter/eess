# Bug 1221: eess-ts says nothing of a brace with one half that names nothing

## Status

- **State:** Draft. Reproduced for [bug 1241](./fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md) on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, TypeScript 5.9, Node 24), which fixed it in eess-py. No red test is written.
- **Severity:** Medium. **A false green**, in released code, and silent: the folder that is misspelt inside the braces is judged by no rule. No project is known to hold one.
- **Origin:** split · the half of [bug 1241](./fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md) that is eess-ts's, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`resideInFolder('src/{lgeacy,domain}/**')` passes over `src/legacy` and says nothing, where `resideInFolder('src/lgeacy/**')` is a finding ("can never
match anything in this project"). A forbidden glob is not part of this record: there braces make no difference, for eess-ts says nothing of a dead one either.

## Root cause

`dead_selectors` (`native/crates/eess-ts-native/src/vacuity.rs:1267`) asks over a tree in which the braces are one leaf, and one half that
matches is an answer. [Bug 1131](./1131-braces-around-names-that-a-glob-misreads-pass-over-those-folders.md) is the neighbour: there the half is a folder that is
there and is misread.

## Fix

The kernel answers which halves of a glob match nothing, given what matches (`dead_halves` in
`native/crates/eess-kernel-native/src/glob_syntax.rs`), with what [bug 1241](./fixed/1241-a-brace-with-one-half-that-names-nothing-is-green.md) decided: a half
is asked with the other braces as they are, and the ending of a file (`*.{ts,tsx}`) is not asked. What is left is to ask it of each leaf that
eess-ts's selection is made of, against the ground that a whole glob is asked of there, and to say it. A right rule may turn red, so the
rules at hand are counted first.

## Verification

- [ ] The rules at hand are counted: which braces have a half that matches nothing, and which of them are right.
- [ ] A red test written first, through `rule.violations()`: the symptom's selection.
- [ ] `**/*.{ts,tsx}` over a project with no `.tsx` stays green.

Deferred: none
