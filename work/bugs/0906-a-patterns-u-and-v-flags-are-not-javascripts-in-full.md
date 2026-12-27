# Bug 0906: a pattern's `u` and `v` flags are not JavaScript's in full

## Status

- **State:** Draft
- **Severity:** Medium — a pattern answers otherwise than `RegExp` does, so a rule selects, checks or waives another set, and
  nothing says so. Each needs `u` or `v` and a character beyond U+FFFF, or `v` and one of three rare forms; none is in the
  1,739 patterns of the recorded cases.
- **Origin:** self-found · the review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks
  111 and 112
- **Reported:** 2026-12-23

## Symptom

Asked of eess-ts by `haveNameMatching(…)` over classes named `𝒳` (U+1D4B3), `é` and `ſ`, and of the matcher itself:

| pattern          | text | Node | eess |
| ---------------- | ---- | ---- | ---- |
| `/^.$/u`         | `𝒳`  | yes  | no   |
| `/^\u{1D4B3}$/u` | `𝒳`  | yes  | no   |
| `/^\p{L}+$/u`    | `𝒳`  | yes  | no   |
| `/^S$/iv`        | `ſ`  | yes  | no   |
| `/^ß$/iv`        | `ẞ`  | yes  | no   |
| `/[a&]/v`        | `a`  | yes  | no   |
| `/[\b]/v`        | `b`  | no   | yes  |

`/^𝒳$/u` and `/^S$/iu` answer as Node does.

**Slow to compile**, found beside it: 5,000 alternatives (`mod0|mod1|…`) take 0.3 s and 10,000 take 1.1 s, where Node takes
0.03 s for the 10,000, so the time grows with the square of their number.

## Root cause

Two:

- **Beyond U+FFFF.** `JsRegex::first` (`native/crates/eess-kernel-native/src/jsre.rs`) searches a text with such a character
  by UTF-16 units, as JavaScript does without `u`, and by whole characters only where the pattern's own text holds one. It
  does not ask for `u` or `v`, with which JavaScript always reads whole characters. Its comment names one case left where it
  differs from JavaScript; there are more.
- **`v`.** The vendored matcher (`native/vendor/regress`, 0.12.0) reads `[\b]`, `[a&]` and the folding of `i` with `v` in
  its own way. Its repository has repaired the second since (`9247c44a8a`, not released).

## Fix

Not built. `JsRegex` reads whole characters where the flags hold `u` or `v`, and by units where they do not, whatever the
pattern's text; a pattern with neither flag that names such a character stays the one case the comment describes. The three
forms of `v` as marked patches of the vendored crate, or refused by name in `jsre::compiled` until they are read, which is
not a pass. The compile time is for a measurement of its own: no rule known has a thousand alternatives.

## Verification

- [ ] Each row above in the kernel's cases recorded from Node
      (`native/crates/eess-kernel-native/tests/eess_pool/js.json`), red before the fix.
- [ ] No recorded answer of any dialect changed, or each named.
