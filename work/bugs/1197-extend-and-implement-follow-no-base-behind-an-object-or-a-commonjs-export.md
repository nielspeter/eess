# Bug 1197: `extend()` and `implement()` follow no base behind an object or what a CommonJS file exports

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.3.0 and after the fix of [bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md); 0.16.0 answers otherwise. It was built once and taken out again before it was merged, see below.
- **Severity:** High. A false green, in released code, in eess-ts since 1.0.0: a rule about the classes of a base passes over a class in a CommonJS project, and nothing says so. `.should().extend(…)` reports the class wrongly.
- **Origin:** split from [bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md) after its fourth and fifth review, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`class A extends Base`, with `Base` from `m`, and `extend('Root')`, where `Base` extends `Root`:

| what `m` has                                             | TypeScript, 0.16.0 | 1.3.0 and now |
| -------------------------------------------------------- | ------------------ | ------------- |
| `module.exports = { Base }`, `module.exports = { ...y }` | found              | **none**      |
| `exports.Base = Base`, `module.exports = Base`           | found              | **none**      |
| `const X = require('./n').Base` in a JavaScript file     | found              | **none**      |
| `const o = { Base }`, and `o.Base`, in a TypeScript file | found              | **none**      |

The base that a class writes itself is found, by its text. What is missed stands above it. A class in a JavaScript file whose base comes from a declaration file is found.

## Reach

In 2,357 JavaScript files of 31 installed packages, asked for the 126 names that a class there extends, 1.3.0 finds 372 pairs of a class and a name. A version that followed CommonJS found 810. TypeScript confirms 802 of these, and the other 8 stand in classes
that could not be matched to TypeScript's.

## Root cause

What a CommonJS file exports is a value, and most often an object. The walk to a base (`native/crates/eess-ts-native/src/rest/followed.rs`) follows names, and reads no object.

## What was tried

The fix of [bug 1191](./fixed/1191-extend-and-implement-follow-no-base-behind-an-export-equals.md) followed names, spreads and member assignments of an object. Each review found forms with a wrong answer, and each mend left others:

- **S7:** barrels that hand each other on lost a base that was first met at the end of a long way. This was the walk itself, and is mended.
- **S8:** in `{ ...lib.errors, ...lib }` the base was lost: `lib.errors` was taken for a part of `lib`, which had been asked before and had no answer.
- **S9:** an `export *` of a file with a `module.exports` or an `export =` kept a name from the next `export *`. TypeScript hands on nothing of an `export =` there (error 2498). This is mended too.
- **S10:** the same with a value that is no name, `module.exports = { Base: f() }`. With no CommonJS file followed, it is gone.
- **S11:** a class was selected by a base it has not, which 1.3.0 never does. In `{ Base: X, ...y }` the later member wins. A mend for that left 26 of 85 forms wrong: a destructured name, a member given later, a class with a static, an annotated constant, a key by a
  constant. What was not listed as unknown counted as not having the name.

A wrong base is worse than none: it makes `.should().extend('X')` green. So nothing of it is left.

## Fix

Not designed. A spike first, with no build. The idea of the last review is to turn the default round: what an object has is unknown, unless the object was read to its end. That is a constant with plain keys, no spread, and no member given later that is not
followed. The same for a later assignment that is not followed: it takes the place of the earlier one. A question that ends at something unknown has no base, and never another.

The spike is to say which of the 438 further pairs that leaves, with no wrong base in the 85 forms, in random graphs of CommonJS files with spreads, and in the real files.

## Verification

- [ ] The spike above, and a decision on it.
- [ ] Red test written first, through the public door: the table above. `packages/ts/tests/a-base-behind-export-equals-is-followed.test.ts` holds nine such forms, and they change with it.

Deferred: none
