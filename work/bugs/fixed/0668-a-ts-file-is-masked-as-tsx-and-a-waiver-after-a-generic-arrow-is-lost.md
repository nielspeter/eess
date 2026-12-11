# Bug 0668: a `.ts` file is masked as TSX, and a waiver after a generic arrow is lost

## Status

- **State:** Fixed — 2026-12-09, in the native release: a `.ts`, `.mts` or `.cts` file's literals are masked
  from a parse of it as TypeScript before its waivers are read, a `.tsx` or JavaScript file's still with JSX
  (eess-ts-native's `reader.rs` and `reader/tsx_mask.rs`; the native-engine work's findings 0002 and 6096).
  Each of the 174 recorded `parseExclusionComments` inputs answers what 8595143 answers with its mask
  parsing the file as its own kind. Reproduced 2026-11-28 on main at 8595143c.
- **Severity:** High — a false green, measured by the enforcement review and reproduced from this
  record's own setup. A nested `eess-exclude-start` whose inner `-end` sits in text the TSX parse
  reads as JSX loses that `-end`, so the outer `-end` closes the inner region instead, and the inner
  waiver covers code it was never written for: exit 0 on a real violation, with the one warning
  naming the wrong rule. Text inside a string can also become a live waiver, through the two maskers
  in turn. No live instance in this repository: its 71 tracked `.ts` files with a directive read the
  same waivers either way. [ADR-012](../../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)'s
  2026-09-13 correction already says property 3, "a masker can only blank more", does not hold.
- **Origin:** self-found · the native-engine work in a separate clone, handed over 2026-11-28.
- **Reported:** 2026-11-28

## Symptom

In a `.ts` file, an `// eess-exclude` directive placed after a generic arrow function
(`<T>(x: T): T => x`) or an angle-bracket type assertion (`<number>v`) is ignored. The finding it
waives is reported, and no warning mentions the directive. The same directive in a file without
the generic arrow applies.

Measured 2026-11-28 at 8595143c, Node 24.22.0, ts-morph 27.0.2, with two files that differ only in
the first line:

```text
Architecture Violation [1 of 1]

  Rule: fx/no-log — that have name matching /^run$/ should not contain call to 'console.log'

  run contains call to 'console.log' at line 5
  src/generic.ts:4 — run
[eess] 1 finding suppressed by inline // eess-exclude comments. They are exemptions, not passes:
  - fx/no-log in src/plain.ts

✗ eess-ts — 1 rule across 1 file · 1 of 1 rule failing · 1 violation (685ms)
```

`plain.ts`'s waiver applies; `generic.ts`'s does not, and is not named anywhere in the output.

A second symptom of the same cause: when the generic arrow sits inside an
`eess-exclude-start`/`-end` region, the `-end` line is masked, the region is dropped (fail-closed),
and the CLI prints `[eess] eess-exclude-start without matching end for rule 'fx/no-log'` although the
end line is in the file.

## Reproduction

From the root of an eess checkout, after `npm ci && npm run build`, in a fixture directory inside the
checkout:

`tsconfig.json`:

```json
{
  "compilerOptions": {
    "strict": true,
    "module": "Node16",
    "moduleResolution": "Node16",
    "target": "ES2022",
    "noEmit": true
  },
  "include": ["src"]
}
```

`src/plain.ts`:

```ts
// eess-exclude fx/no-log: control file, no generic arrow above
export function run(): void {
  console.log('plain')
}
```

`src/generic.ts`:

```ts
export const id = <T>(x: T): T => x

// eess-exclude fx/no-log: same waiver, after a generic arrow
export function run(): void {
  console.log('generic')
}
```

`waiver.rules.ts`:

```ts
import { project, functions, call } from '@nielspeter/eess-ts'
const p = project('tsconfig.json')
export default [
  functions(p)
    .that()
    .haveNameMatching(/^run$/)
    .should()
    .notContain(call('console.log'))
    .rule({ id: 'fx/no-log' }),
]
```

```sh
node ../packages/ts/dist/cli/bin.js check waiver.rules.ts; echo exit $?
```

Prints the output above and `exit 1`. Writing the arrow as `<T,>(x: T): T => x` (the TSX
disambiguation) makes the waiver apply.

## The false greens

Measured by the enforcement review of [PR #350](https://github.com/nielspeter/eess/pull/350), with the
rule and the `tsconfig.json` above.

**A widened waiver, Prettier-clean.** `src/generic.ts`:

```ts
// eess-exclude-start fx/other: outer waiver, for a rule this run does not check
// eess-exclude-start fx/no-log: inner waiver, meant to cover id alone
export const id = <T>(x: T): T => x
// eess-exclude-end
export function run(): void {
  console.log('generic')
  // eess-exclude-end
}
```

The CLI prints `[eess] eess-exclude-start without matching end for rule 'fx/other'`, then that 1
finding was suppressed for `fx/no-log`, then `✓ eess-ts — 1 rule across 1 file · 0 failing`, and exits 0. With `<T,>` it reports the violation and exits 1. The `-end` on line 4 is JSX text and is blanked;
the one on line 7 is inside `run`'s braces, which the TSX parse reads as a JSX expression, so it
survives, and the kernel's block stack closes the innermost frame
(`packages/core/src/exclusion-comments.ts` line 162 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/exclusion_comments.rs`)): `fx/no-log`'s region now runs to line 7. Reproduced
again by the coordinator from this record's setup: exit 0, and exit 1 with `<T,>`.

**A string read as a waiver, contrived.** After a generic arrow, `[id, "{", "// eess-exclude fx/no-log:
…"]` on one line: the `{` in the string opens a JSX expression, the blanked JSX text takes the string's
opening quote, and the kernel's default masker, run over that output, reads the `//` as a comment.
The default alone finds no waiver there; with eess-ts's masker first it finds one. It needs a layout
Prettier would split. (The method review tried seven shapes for an added waiver and found none; this
one goes through both maskers.)

The case below, one region whose `-end` is blanked, is the fail-closed half.

## Root cause

`maskTsLiterals` (`packages/ts/src/core/ts-comment-mask.ts` line 69 at 8595143 (deleted at the native cutover; now `proto/eess-native/crates/eess-ts-native/src/reader/tsx_mask.rs`)), the masker eess-ts injects into the
kernel's exclusion-comment parser (`packages/ts/src/core/exclusion-comments.ts` line 24 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-ts-native/src/reader.rs`),
[ADR-012](../../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)), parses every file as TSX:

```ts
const sourceFile = scratch.createSourceFile(`/scan/${path.basename(filePath)}.tsx`, sourceText, {
```

(`packages/ts/src/core/ts-comment-mask.ts` line 73 at 8595143), so that JSX text in a `.tsx` file is blanked
(`SyntaxKind.JsxText`, line 64). In TSX, `<T>` and `<number>` open a JSX element, so the text after
them, up to the next `{` or `<`, parses as JSX text and is blanked with the other literals. The
mask output for `generic.ts`, read directly from `dist/core/ts-comment-mask.js`:

```text
"export const id = <T>              \n\n                                                             \n                            {\n  console.log(         )\n}\n"
```

The directive line is all spaces. With `<T,>` the line survives. A directive inside a function body
survives too, because the `{` opens a JSX expression and the parse is back in code; the loss
depends on where the directive sits.

[Bug 0421](../0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md) is the same
silence for files the kernel cannot lex at all; this one is a file it can lex, lexed as the wrong
language.

Related: [bug 0291](../0291-the-markdown-masker-honours-a-directive-inside-code.md), the Markdown masker honouring a directive inside code, the same class for another file type.

## Fix

Not designed. The obvious candidate is to parse with the file's own extension (`.ts` as TS, `.tsx`
and `.jsx` as TSX), so the JsxText case stays covered where JSX can occur. What a `.js` file should
be parsed as needs deciding.

## Verification

- [x] Red first: a test through the public CLI or `check()` on a `.ts` fixture with a generic arrow
      above a waived finding, expecting the finding suppressed. It is reported today.
      _Done:_ `reader::tests::waivers_are_read_behind_a_parse_of_the_file_s_own_kind` and
      `tsx_mask::tests::without_jsx_a_generic_arrow_and_a_type_assertion_open_no_jsx_text`; through the CLI
      on the native release's tree (2026-12-09), the Reproduction's two files with the waiver above the
      read ([bug 0304](./0304-a-body-finding-points-at-the-declaration-not-the-read.md)) exit 0, both suppressed.
- [x] The same for an angle-bracket type assertion (`<number>v`) above the waiver. _Done:_ through the
      CLI, exit 0, suppressed.
- [x] A `.tsx` fixture with `// eess-exclude` text inside JSX children still produces no exclusion
      (the case the TSX parse exists for). _Done:_ through the CLI, the finding is reported (exit 1).
- [x] An `eess-exclude-start`/`-end` region around a generic arrow applies and prints no
      "without matching end" warning. _Done:_ through the CLI, exit 0, no warning.
- [x] Red first, the false green: the nested fixture above exits 1 and reports `fx/no-log` on `run`;
      it exits 0 today. _Done:_ through the CLI, exit 1, `fx/no-log` on `run`.
- [x] Red first, the string: the one-line fixture above suppresses nothing; it suppresses the finding
      today. _Done:_ through the CLI, exit 1, the finding reported.
- [x] `npm run validate` green. _Done-otherwise:_ every `check:` gate of `validate` and `format:check` exit 0 on the native release's tree.

Deferred: none
