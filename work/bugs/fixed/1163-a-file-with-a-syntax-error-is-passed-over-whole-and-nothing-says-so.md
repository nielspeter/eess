# Bug 1163: a file with a syntax error is passed over whole by eess's own rules, and nothing says so

## Status

- **State:** Fixed — 2026-12-29, on `fix-eess-ts-files-passed-over`: a project that holds such a file is refused by name, and so is each rule over it.
- **Severity:** High. **A false green, in released code** (1.0.0 to 1.1.0): `✓ … 0 failing` and exit 0 over a file no rule could look into.
- **Origin:** self-found · the comparison of what eess's own matchers find with 0.16.0's findings (`native/conformance/replay/ts-findings.mjs`) over installed `.d.cts` files, 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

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

oxc's parser hands back a program with nothing in it for a file it gives up on, and says so in a flag, `fatal_error`. The readers of a file took the program and not the flag, so each fact of the file was
empty, and nothing carried that nobody had read it.

It had been met once and filed as a limit: the known differences of the recorded cases held one of a file with a syntax error whose expressions "are not found" (finding 5140,
`native/conformance/cases/ts-identity/`). They hold it no more: it is a decided answer under this record, the refusal. And one of eess-ts's own tests
(`packages/ts/tests/helpers/comment-matcher-reports-every-hit.test.ts`) was green by it: what it left of a file did not parse, so no rule found anything in it. It leaves code now, and asks that a rule finds some.

## Fix

**The project is refused**, as [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) decided for a file that cannot be opened, for the same reason in its words: read as a file with no code, every rule passed over it. The refusal names each
such file at its line with what the parser met, ten at most and a count, and how to have the rules judged without them (`native/crates/eess-ts-native/src/project/unread.rs`). A run says it once: the first refused rule in full,
each later one by the first (`said_once`, `native/crates/eess-kernel-native/src/rule_file.rs`), for the refusal of a file that cannot be opened too. No baseline, waiver or `--changed` takes it away, and under `--watch` it goes when the file is whole again.

It does not say "a syntax error", since a parser of ours can give up where TypeScript's does not. The two were compared over 27,505 installed files: 8 that both refuse, 7 that only ours did, all of
them JavaScript with JSX, mended first as [bug 1164](./1164-a-javascript-file-with-jsx-is-passed-over-whole.md), 3 where ours complains and reads on, and none that only TypeScript's refuses.

**Its reach is wider than eess-py's**, where only the rules that select the file fail. Counted before that was taken: of the 352 tsconfigs of 23 projects on the machine this was built on, none holds a file that is
given up on, broken on purpose or not. An import graph, a cycle and an unused export are read from the whole project, so for those rules there is no smaller reach.

**What is lost against 0.16.0**: it judged such a file by what TypeScript's parser makes of the text after the error, and found the call in all fifteen. This engine's parser hands back nothing after it gives up, so
there is nothing to judge, and the file is named instead.

**Not refused**: a package's file in `node_modules`, as in [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md); and a file of a kind TypeScript does not read, such as a stylesheet an import leads to.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-file-no-one-could-parse-refuses-its-project.test.ts`: eight kinds of broken file by `modules()` and `functions()`, twelve at once, the way out as the refusal says it, a file an import brings back, a stylesheet, and a ts-morph project the caller made; red on the engine before.
- [x] The fifteen files of the table: 13 refused by their line, 2 found. The 27,505 installed files as one project's own: refused by 8 of them, and TypeScript's parser finds an error in each of the 8.
- [x] `--watch` over a file half written and whole again, `--changed`, and `baseline`, run by hand.

Deferred: none
