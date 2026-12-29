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

**The flag tells of one way in four.** It is set only where the parser hands back nothing at all. Without it, with `fatal_error` false:

- it stops at a character it does not know (`#`, `@` where none can stand, a NUL) and hands back the statements before it;
- it reads code, drops it and goes on, with a diagnostic: a call in the second class of `class A extends B, c() {}`; or with none: decorators before `export { x }`, `export *`, `export =`;
- it reads the character after a stray `\` into a name, a quote or a backtick among them, and what that opened is no string;
- it takes `<!--` for a comment ([bug 1169](./1169-code-after-an-html-comment-mark-is-passed-over.md)).

And a file in UTF-16 is decoded as UTF-8 before the parser sees it, and a `#!` line behind a byte order mark stopped it at the second character.

It had been met once and filed as a limit: the known differences of the recorded cases held one of a file with a syntax error whose expressions "are not found" (finding 5140,
`native/conformance/cases/ts-identity/`). They hold it no more: it is a decided answer under this record, the refusal. And one of eess-ts's own tests
(`packages/ts/tests/helpers/comment-matcher-reports-every-hit.test.ts`) was green by it: what it left of a file did not parse, so no rule found anything in it. It leaves code now, and asks that a rule finds some.

## Fix

**The project is refused**, as [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md) decided for a file that cannot be opened, for the same reason in its words: read as a file with no code, every rule passed over it. The refusal names each
such file at its line with what the parser met, ten at most and a count, and how to have the rules judged without them (`native/crates/eess-ts-native/src/project/unread.rs`). A run says it once: the first refused rule in full,
each later one by the first (`said_once`, `native/crates/eess-kernel-native/src/rule_file.rs`), for the refusal of a file that cannot be opened too. No baseline, waiver or `--changed` takes it away, and under `--watch` it goes when the file is whole again.

It does not say "a syntax error", since a parser of ours can give up where TypeScript's does not. The two were compared over 27,505 installed files: 8 that both refuse, 7 that only ours did, all of
them JavaScript with JSX, mended first as [bug 1164](./1164-a-javascript-file-with-jsx-is-passed-over-whole.md), 3 where ours complains and reads on, and none that only TypeScript's refuses.

**A file is taken only if all of it is in the program** (`native/crates/eess-ts-native/src/reader/json/whole.rs`). What stands between two statements, and in a module's block, must be white space or a comment: asked of every file. Where the parser had something to say, each
name and literal of the text, by its tokens, must lie in one of the program's: asked of those files alone, since it takes a second reading. It lists no message of the parser's, so a new one needs no mending here. A file in UTF-16 is refused by name with what to do (save it as UTF-8); a byte order mark before
`#!` is read. A file that `files` in a tsconfig names is a source whatever it is called (`src/X.TS`, `bin/cli`), and the refusal says to take it out of `files` there, for which `exclude` does nothing.

Not refused: what only TypeScript's checker complains of and the parser reads whole. A decorator before `export class A {}` is legal, read, and a call in it is found.

**A known limit**: of a word that is a keyword in some places and stands alone, nothing is asked, since it is in no node of its own where it is one. `const { ...a: type } = b` is read as `const { ...a } = b`. TypeScript has an error there, and a call behind such a word is refused (`const { ...a: type = run() } = b`).

**And one of code that runs**: `await []`, `await { … }` and `await !a` at the top level, with no import or export above them, in a file that is not `.mts` or `.mjs`. The parser takes such a file for a script, where `await` is a name, and gives up. It is refused by name, where 1.1.0 read it as an empty file. `export {}` above it is the way out, and any import there. `await run()` and `await [run()]` are read, their calls found.

**`baseline` keeps the file.** Over a refused project it wrote the baseline without all that had been accepted (`1 → 0 entries`), since no finding was found; so it did for a file that cannot be opened. Where every rule was refused it writes nothing now, and where something was not judged and the file would lose entries, neither:
it says so, with what to fix, and exits 1 as before (`kept`, `native/crates/eess-kernel-native/src/cli.rs`; for `eess baseline` in Python too). What was not judged is a rule that was refused, that examined nothing or was left undecided on something, and a rule file that did not load; a finding no baseline accepts is not enough, since a waiver that states no reason is one, of a rule that was judged (0.16.0's recorded `baseline-rewrite`). Where nothing would be lost, the other rules' findings are written, as before.

**Its reach is wider than eess-py's**, where only the rules that select the file fail. Counted before that was taken: of the 352 tsconfigs of 23 projects on the machine this was built on, none holds a file that is
given up on, broken on purpose or not; and of the 305 of them still there when a file read in part came to be refused too, none is. An import graph, a cycle and an unused export are read from the whole project, so for those rules there is no smaller reach.

**What is lost against 0.16.0**: it judged such a file by what TypeScript's parser makes of the text after the error, and found the call in all fifteen. This engine's parser hands back nothing after it gives up, so
there is nothing to judge, and the file is named instead.

**Not refused**: a package's file in `node_modules`, as in [bug 0910](./0910-a-source-file-eess-ts-cannot-read-is-passed-over-in-silence.md); and a file of a kind TypeScript does not read, such as a stylesheet an import leads to.

## Verification

- [x] Red test written first, through the public door: `packages/ts/tests/a-file-no-one-could-parse-refuses-its-project.test.ts`: eight kinds of broken file by `modules()` and `functions()`, twelve at once, the way out as the refusal says it, a file an import brings back, a stylesheet, and a ts-morph project the caller made; red on the engine before.
- [x] The fifteen files of the table: 13 refused by their line, 2 found. The 27,505 installed files as one project's own: refused by 8 of them, and TypeScript's parser finds an error in each of the 8.
- [x] Read in part, red on the engine before: `packages/ts/tests/a-file-read-in-part-refuses-its-project.test.ts`: fifteen forms as `.ts` and as `.js`, each refused by its line; six that are whole, judged; UTF-16, the names `src/X.TS` and `bin/cli`. 37 of its 49 tests are red on the engine before, which let the call of all fifteen pass.
- [x] **An instrument that would have seen it, kept**: `native/conformance/replay/whole-files.mjs` asks TypeScript's own tree which names and literals a text has, and the engine which it holds. 459 forms (written from the 267 places where the parser goes on after an error, and those above) in the crate's tests too; 240,000 files made by breaking installed ones; the 27,505 installed: 8 refused, none read in part. What the rule costs is lost in the noise: one rule over 27,497 of them took 12.8 s before and 12.9 s after, three runs each, 12.2 to 13.6.
- [x] TypeScript's checker, Node, esbuild and Babel over each form refused here: none runs or compiles one, but for the two marks of [bug 1169](./1169-code-after-an-html-comment-mark-is-passed-over.md) in a plain script. The legal decorators (`@dec export class A {}`, `@dec export default class {}`, two of them, in a namespace) are read as ts-morph reads them.
- [x] `baseline`: `packages/ts/tests/cli/a-source-file-that-cannot-be-read.test.ts`, `packages/py/tests/test_baseline.py`, and the kernel's `a_baseline_is_not_written_over_what_a_run_could_not_judge`.
- [x] `--watch` over a file half written and whole again, `--changed`, and `baseline`, run by hand.

Deferred: none
