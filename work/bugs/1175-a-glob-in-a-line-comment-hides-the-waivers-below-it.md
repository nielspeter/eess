# Bug 1175: a glob in a `//` comment hides the waivers below it, and can join two regions

## Status

- **State:** Draft. Reproduced through `eess-ts check` of the released 1.2.0; 0.16.0 reads the text alike. No red test is written.
- **Severity:** High. **A false green, in released code**, where two waived regions of one rule stand in one file. The run counts the finding among those a comment waived (`3×`, without their lines), and says nothing else. Not known to be met.
- **Origin:** self-found · [bug 1171](./fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

```ts
export function f() {
  // eess-exclude-start x/no-bad: the first
  bad(1) // as src/*.ts does
  // eess-exclude-end
  bad(2)
  // eess-exclude-start x/no-bad: the second
  bad(3) /* c */
  // eess-exclude-end
}
```

`functions(p).should().notContain(call('bad'))` with that id **exits 0**. Without the comment on `bad(1)` it is red on `bad(2)`, as it should be. The two regions are read as one, lines 2 to 8.

A waiver of one line below such a comment is lost where a `*/` comes after it: that one fails closed.

## Root cause

`mask_ts_literals` in `native/crates/eess-ts-native/src/reader.rs` blanks from each `/*` to the next `*/`, "wherever `/*` stands, a comment or not". In `// as src/*.ts` it is not one. Everything down to the end of the next real block comment is blanked: here one `-end` and one `-start`. It is stock's own expression, `/\/\*[\s\S]*?\*\//g`, kept at the cutover.

Any `/*` in a line comment does it: a glob, a route (`/api/*`), a commented-out `/*`. A block comment below it is needed too, and in a file with JSX `{/* … */}` is one.

The kernel's own mask, which runs behind it, steps over a `//` comment first and has not this fault. A file eess-ts does not read, it reads rightly.

## Fix

Not built. The loop steps over a `//` comment to the end of its line before it looks for `/*`: the literals are blanked by then, so a `//` that still stands begins a comment. Not asked: whether a recorded answer of stock's moves with it. The kernel's mask blanks block comments behind it in any case, so the loop may not be needed at all: that is the first thing to try.
