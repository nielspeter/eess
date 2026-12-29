# Bug 1174: a `//` waiver behind a JSX tag on its line is lost

## Status

- **State:** Draft. Reproduced through `eess-ts check` of the released 1.2.0; 0.16.0 reads the text alike. No red test is written.
- **Severity:** Low: it fails closed, the finding stays red, and nothing says why.
- **Origin:** self-found · [bug 1171](./fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

A waiver at the end of a line of code covers the line below it. Behind a tag it does not:

```tsx
const icon = <i>x</i> // eess-exclude x/no-bad: why
bad(icon)
```

| what stands before `//`         | the waiver |
| ------------------------------- | ---------- |
| `1`, or `<i />`                 | read       |
| `<i>x</i>`                      | **lost**   |
| `<i a={1} />`, or `<i a="1" />` | **lost**   |

## Root cause

`opens_regex` in `native/crates/eess-kernel-native/src/mask.rs` takes a `/` for the start of a regular expression unless a name, a number, `)` or `]` stands before it. In `</i> //` the slash of the tag stands behind `<`, so `/i> /` is blanked as an expression, and with it the first slash of the comment. In `/> //` behind `}` or a quote it is the same.

[Bug 1171](./fixed/1171-a-waiver-in-the-braces-of-jsx-is-not-read.md) mended it for `/*` alone, which it could not do without.

## Fix

Not built. Two ways, the first recommended:

- eess-ts blanks the slash of each tag before the kernel's mask runs, as it blanks literals. It knows the tags, so nothing is guessed, and the kernel's own answers stay.
- In a file that may hold JSX, the kernel ends no expression at a slash with another behind it. That is one line, and it loses the waiver in `/a/// eess-exclude …`, which is read today.
