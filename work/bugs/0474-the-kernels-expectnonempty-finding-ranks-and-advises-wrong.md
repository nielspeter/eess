# Bug 0474: the kernel's `.expectNonEmpty()` finding outranks a dead glob and advises a remedy that cannot work

## Status

- **State:** Draft — recorded 2026-10-18 from PR #236's review (enforcement). Read from the source; no red test yet.
- **Severity:** Low — loud, not silent. The rule reds either way, but the message sends the author to
  the wrong edit.
- **Origin:** self-found · PR #236's review, 2026-10-18.
- **Reported:** 2026-10-18

## Symptom

At the native cutover `zeroExaminedFinding` is eess-kernel-native
(`crates/eess-kernel-native/src/vacuity.rs`, `unmet_expect_non_empty_violation` about line 59, and
its ranking), which keeps stock 8595143's order and wording; terminal-builder.ts (lines 309-326) is
gone.

The kernel's `zeroExaminedFinding` (`packages/core/src/terminal-builder.ts` lines 309-326 at 8595143) has two problems.

**It ranks the unmet `.expectNonEmpty()` above the dead-glob diagnosis.** A glob typo is therefore
reported as an unmet declaration, not as the glob that matched nothing.

**The unmet text's remedy is wrong on two rule shapes:**

- On a `.notExist()`-shaped rule it says "fix the selection". A non-empty selection then fails the
  condition, so the rule can never pass ([bug 0466](./fixed/0466-expectnonempty-is-offered-for-a-glob-typo-on-a-cardinality-rule.md)).
- On a positive rule it says "remove .expectNonEmpty()". Removing it only swaps the finding for the
  zero-examined one, the shape ts-archunit bug 0069 recorded in eess-ts.

eess-ts was given its own finding for the `.notExist()` shape in [bug 0467](./fixed/0467-eess-ts-expectnonempty-does-nothing.md).

**Seen again, 2026-12-28, through a Python host** (eess-py 1.0.0 from PyPI; the trial on the first Python adopter, measured
here on an invented project). A rule that says a call must be there, `calls(p).….call("depot.shared.stocktake")
.should().expect_non_empty()`, is told by its only finding to "remove .expect_non_empty()", which would leave a rule
that asks nothing: the positive shape above, met by an adopter whose rule was of exactly that kind. What the same
finding drops and how it words a Python rule is
[bug 1116](./1116-the-finding-of-an-unmet-expect-non-empty-drops-the-rules-suggestion-and-speaks-of-a-corpus.md).

## Fix

- Rank a nameable dead glob above the unmet declaration, as eess-ts's floor does.
- Word the finding per shape. Once [plan 0456](../plans/completed/0456-kernel-notexist-and-dead-glob.md)'s `notExistCondition` lets the kernel recognise a
  `.notExist()`, report that combination as never able to pass, as eess-ts does.

## Verification

- [ ] Red first: a kernel rule with a dead glob and `.expectNonEmpty()` reports the declaration, not the glob
- [ ] Green: the glob is named first, and each shape's remedy works

Deferred: none
