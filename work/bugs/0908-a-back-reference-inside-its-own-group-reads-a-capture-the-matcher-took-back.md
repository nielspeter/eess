# Bug 0908: a back-reference inside its own group reads a capture the matcher took back

## Status

- **State:** Draft — reproduced on the vendored matcher, 2026-12-23; not fixed.
- **Severity:** Medium — by kind it is a false green (a pattern matches a text it does not match, or
  misses one it matches), in every dialect; but it takes a pattern that refers to a group from inside
  that same group, which has no ordinary use.
- **Origin:** self-found · the comparison with Node made for
  [bug 0905](./fixed/0905-a-loop-in-a-loop-forgets-its-count-and-never-ends-or-matches-otherwise.md);
  a separate cause, so recorded here and not folded into that fix.
- **Reported:** 2026-12-23

## Symptom

| pattern         | text  | Node       | eess           |
| --------------- | ----- | ---------- | -------------- |
| `^(a\|a\1)c$`   | `aac` | no match   | **matches it** |
| `(c\|\1(?:))c$` | `c`   | matches it | **no match**   |

In ECMAScript a back-reference to a group that has not ended matches the empty text, so the first
pattern is `^(a|a)c$`.

## Reproduction

The patterns above through `regress` 0.12.0 as vendored, with
[bug 0905](./fixed/0905-a-loop-in-a-loop-forgets-its-count-and-never-ends-or-matches-otherwise.md)'s
patch and without it. Of 80,000 random patterns, 12,920 held such a back-reference and 231 of them
gave an answer that is not Node's; no other pattern did.

## Root cause

`EndCaptureGroup` in `native/vendor/regress/src/classicalbacktrack.rs` writes the group's end and
pushes nothing on the backtrack stack. When the matcher goes back into the group, the end of the round
it gave up is still there, so a back-reference inside the group finds a capture where there is none.

## Fix

Not built. Upstream repaired it on 2026-10-18, after 0.12.0 and not released: `452f230884`, "Save
capture group state when exiting a group", four lines in the same file. Measured with it and
[bug 0905](./fixed/0905-a-loop-in-a-loop-forgets-its-count-and-never-ends-or-matches-otherwise.md)'s
patch together, none of the 80,000 patterns differed from Node. The recorder of that bug's test
(`native/crates/eess-kernel-native/tests/js_loops/record.mjs`) leaves such patterns out, naming this
record; the fix takes that line away and records the set again.

It costs one more entry on the backtrack stack for each group that ends, which is unmeasured here.

## Verification

- [ ] Red test written first: the two patterns above beside Node's answers.
- [ ] The recorder's exception removed, and the set recorded again.
- [ ] A slow pattern with many groups timed before and after.
