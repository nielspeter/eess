# Bug 0668: a `.ts` file is masked as TSX, and a waiver after a generic arrow is lost

## Status

- **State:** Draft — reproduced 2026-11-28 on main at 8595143c; no red test yet, and the fix is not
  designed.
- **Severity:** Medium — a false red, and an honesty gap. A waiver that should apply does not, and
  nothing says so: the "suppressed nothing" warning ([bug 0255](./fixed/0255-an-exclusion-comment-that-cannot-apply-is-inert.md)) reads the same masked text, so it
  never sees the directive. Nothing passes that should fail: the mask can only remove directives,
  never add one.
- **Origin:** found by the native-engine work in a separate clone, handed over 2026-11-28.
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

## Root cause

`maskTsLiterals` (`packages/ts/src/core/ts-comment-mask.ts:69`), the masker eess-ts injects into the
kernel's exclusion-comment parser (`packages/ts/src/core/exclusion-comments.ts:24`,
[ADR-012](../../adr/012-the-kernel-borrows-a-lexer-it-cannot-own.md)), parses every file as TSX:

```ts
const sourceFile = scratch.createSourceFile(`/scan/${path.basename(filePath)}.tsx`, sourceText, {
```

(`packages/ts/src/core/ts-comment-mask.ts:73`), so that JSX text in a `.tsx` file is blanked
(`SyntaxKind.JsxText`, `:64`). In TSX, `<T>` and `<number>` open a JSX element, so the text after
them, up to the next `{` or `<`, parses as JSX text and is blanked with the other literals. The
mask output for `generic.ts`, read directly from `dist/core/ts-comment-mask.js`:

```text
"export const id = <T>              \n\n                                                             \n                            {\n  console.log(         )\n}\n"
```

The directive line is all spaces. With `<T,>` the line survives. A directive inside a function body
survives too, because the `{` opens a JSX expression and the parse is back in code; the loss
depends on where the directive sits.

[Bug 0421](./0421-a-waiver-in-a-file-the-kernel-cannot-lex-is-ignored-in-silence.md) is the same
silence for files the kernel cannot lex at all; this one is a file it can lex, lexed as the wrong
language.

## Fix

Not designed. The obvious candidate is to parse with the file's own extension (`.ts` as TS, `.tsx`
and `.jsx` as TSX), so the JsxText case stays covered where JSX can occur. What a `.js` file should
be parsed as needs deciding.

## Verification

- [ ] Red first: a test through the public CLI or `check()` on a `.ts` fixture with a generic arrow
      above a waived finding, expecting the finding suppressed. It is reported today.
- [ ] The same for an angle-bracket type assertion (`<number>v`) above the waiver.
- [ ] A `.tsx` fixture with `// eess-exclude` text inside JSX children still produces no exclusion
      (the case the TSX parse exists for).
- [ ] An `eess-exclude-start`/`-end` region around a generic arrow applies and prints no
      "without matching end" warning.
- [ ] `npm run validate` green.

Deferred: none
