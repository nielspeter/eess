# Bug 0568: a zero-width fix (an insertion) escapes `applyFixes`' overlap check

## Status

- **State:** Draft — found by PR #283's architect review, 2026-10-30, by reading the code; latent:
  no fix in the family is zero-width today. No red test yet.
- **Severity:** Low — no runtime effect today; the first emitter of an insertion meets it.
- **Origin:** self-found · PR #283's architect review.
- **Reported:** 2026-10-30

## Symptom

At the native cutover applyFixes' overlap check is in eess-kernel-native
(`crates/eess-kernel-native/src/apply_fixes.rs`, the overlap predicate about lines 29-30);
`packages/core/src/apply-fixes.ts` only calls it. The fix (treat a zero-width span as overlapping)
goes there.

`overlaps` (`packages/core/src/apply-fixes.ts` line 21 at 8595143) is `a.start < b.end && b.start < a.end`. A fix
with `start === end` (an insertion) overlaps nothing under it, so it is applied beside any other
edit at its offset, and the outcome depends on the order the rules happened to report in.
Corrected 2026-10-30 from a measurement (PR #283's re-check): the first version said two
insertions apply in report order (they apply in reverse) and that a replacement removes an
insertion at its offset (only when the insertion is reported first; the other order keeps both).
Over `abcdef`, with `applyFixes(…, { write: true })` on main's build,

```text
two insertions at 2, X then Z                "abZXcdef" applied 2 skipped 0
two insertions at 2, Z then X                "abXZcdef" applied 2 skipped 0
insertion X, then replacement [2,4)->YY      "abYYdef" applied 2 skipped 0
replacement [2,4)->YY, then insertion X      "abXYYef" applied 2 skipped 0
```

Two insertions come out in reverse report order. An insertion reported before a replacement at
its offset is applied first, and the replacement's span then covers the inserted text: `abYYdef`
loses the insertion and keeps the `d` it should have replaced. Every case reports `skipped 0`.

`movedLinkFix` and `beLinked`'s fix both replace a non-empty span, so nothing in the family
emits an insertion today. [Bug 0564](./fixed/0564-two-identical-fixes-cancel-each-other.md)'s fold already makes two identical insertions one edit.

## Fix

Treat two fixes as overlapping when their spans touch at a zero-width end (`a.start <= b.end &&
b.start <= a.end` where either is zero-width), so a different insertion beside or at another
edit is skipped, not guessed.

## Verification

- [ ] Red test written first: two different insertions at one offset are both skipped; an
      insertion at the start of a replacement is skipped with it.
- [ ] Two identical insertions are still one edit.
- [ ] A changeset naming `@nielspeter/eess`.
- [ ] `npm run validate` green.

Deferred: none
