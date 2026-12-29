# Bug 1175: a glob in a `//` comment hides the waivers below it, and can join two regions

## Status

- **State:** Fixed — 2026-12-29, on `a-waiver-in-jsx-braces`: a `/*` in a `//` comment opens nothing. Reproduced through `eess-ts check` of the released 1.2.0; 0.16.0 reads the text alike.
- **Severity:** High. **A false green, in released code**, where two waived regions of one rule stand in one file. The run counts the finding among those a comment waived (`3×`, without their lines), and says nothing else. Not known to be met.
- **Origin:** self-found · [bug 1171](./1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), 2026-12-29
- **Reported:** 2026-12-29 · **Fixed:** 2026-12-29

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

[Bug 1171](./1171-a-waiver-in-the-braces-of-jsx-is-not-read.md) gave it another way in, which its review found before it was merged: with the second region in braces, the end of that one closed the first, and a run that was red was green.

A waiver of one line below such a comment is lost where a `*/` comes after it: that one fails closed.

## Root cause

`mask_ts_literals` in `native/crates/eess-ts-native/src/reader.rs` blanks from each `/*` to the next `*/`, "wherever `/*` stands, a comment or not". In `// as src/*.ts` it is not one. Everything down to the end of the next real block comment is blanked: here one `-end` and one `-start`. It is stock's own expression, `/\/\*[\s\S]*?\*\//g`, kept at the cutover.

Any `/*` in a line comment does it: a glob, a route (`/api/*`), a commented-out `/*`. A block comment below it is needed too, and in a file with JSX `{/* … */}` is one.

The kernel's own mask, which runs behind it, steps over a `//` comment first and has not this fault. A file eess-ts does not read, it reads rightly.

## Fix

The loop steps over a `//` comment to the end of its line: the literals are blanked by then, so a `//` that still stands begins a comment.

**The loop is needed.** The first idea was to leave block comments to the kernel's mask, which steps over `//` and reads both texts rightly. But that mask guesses where a regular expression begins, and a block comment left in the text is one more thing for it to guess wrong: in ``i++ / 2 /* don`t */`` it takes `/ 2 /` for an expression and the quote behind it for the start of a template, and the waivers below are lost. A test holds it.

## Who is affected

A run can turn red that was wrongly green: one rule, two waived regions in one file, a `/*` in a `//` comment inside the first or a mark behind a JSX tag ([bug 1174](./1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md)), and a violation between the two.

**Would an error at a `-start` met inside an open region of the same rule have caught it?** No: in each of the texts of this record, of [bug 1174](./1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md) and of the review, the second `-start` was hidden together with the first `-end`, so no parser met it. Where the `-end` alone is hidden, the run is red today: "without matching end". What the three share is that a mask guesses at what a comment is: [bug 1176](../1176-eess-ts-looks-for-comments-its-parser-has-already-found.md).

## Verification

- [x] Red test first, through `eess-ts check`: `packages/ts/tests/cli/a-region-ends-where-it-is-written.test.ts`, the text above and the review's, both exit 0 before.
- [x] Two sabotage rows, the `//` comment not stepped over and the block comments left to the kernel, each broken in place and red. With the whole loop taken out, the tests of this record, of [bug 1174](./1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md) and of a comment beside a literal are red.
- [x] The engines' tests of the kernel, eess-ts and the seam with the recorded cases: 1,117 passed, none failed. No recorded or decided answer moved for this record; three did for [bug 1174](./1174-a-waiver-behind-a-jsx-tag-on-its-line-is-lost.md).

Deferred: none
