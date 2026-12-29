# Bug 1163: a file with a syntax error is passed over whole by eess's own rules, and nothing says so

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.0.7 and on this tree; no red test is written, and how it is mended is not decided.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0): `✓ … 0 failing` and exit 0 over a file no rule could look into.
- **Origin:** self-found · the comparison of what eess's own matchers find with 0.16.0's findings (`native/conformance/replay/ts-findings.mjs`) over installed `.d.cts` files, 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/a.ts`:

```ts
eval('1')
export const b = 1 +
```

`modules(p).should().notContain(call('eval'))` is red on 0.16.0 and passes on 1.0.7 and on this tree:

```
✓ eess-ts — 1 rule across 1 file · 0 failing (44ms)
```

Fifteen kinds of broken file were asked, each with that call on its first line, before the error. 0.16.0, whose parser is TypeScript's own and goes on after an error, finds
the call in all fifteen.

| the second line                                                                                                                                                                                                                                            | 1.0.7 and this tree |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------- |
| `export const a = function f(): void;`, `const = 1`, `const a = ;`, `function g( { return 1 }`, `if (a { b() }`, `class K { m( }`, `const o = { a: 1,, b: 2 }`, `const s = 'unclosed`, `const b = 1 +`, `}`, `let a = 08n`, `enum E { a = }`, `type T = {` | **passed over**     |
| `return 1`, `let x = 1; let x = 2` with an `await`                                                                                                                                                                                                         | found               |

The file is still selected: `modules(p).should().notExist()` reports all fifteen, and the run counts it among the files it looked at. So the sentence "across 1 file" is
the only one a reader has, and it says the opposite.

A function of one's own is not affected so: it is refused by name for such a file (`the file does not parse`), with what to do.

**Who meets it.** A TypeScript project that runs its compiler fails there first. Not so: a JavaScript project with no compiler; a file the compiler leaves out and eess
does not; a run of eess before the compiler's, or in an editor while a line is half written; a `.d.ts` under `skipLibCheck`. Four of the 2,054 `.d.cts` and `.d.mts` files installed
here hold such an error (`export = function f(): T;`), published by their package.

## Root cause

By reading, not settled: the engine reads a file with oxc's parser, which gives up at most syntax errors with no tree, and the facts of the file are then empty. Nothing carries
that the file was not read as far as the rule that asks it.

## Fix

Not built, and to be decided. [ADR-009](../../adr/009-agent-first-failure-surfaces.md) and [ADR-016](../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) rule out the silence: what
could not be read is a finding, or the rule is refused by name, as a function of one's own is already. Which of the two, and whether a rule that needs nothing from inside the file is
judged as before, is the decision. The other way, TypeScript's own recovery, is what 0.16.0 had; the crate's mirror of its parser could give it for some reads.

## Verification

- [ ] The decision, recorded with what it costs an adopter whose run holds such a file.
- [ ] Red test written first, through the public door: the fifteen files, by `modules()`, `classes()` and `functions()`.
- [ ] The number a run prints counts no file as looked at that was not read.

Deferred: none
