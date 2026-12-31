# Bug 0837: a reasonless waiver's finding says it suppresses a real finding when it suppresses nothing

## Status

- **State:** Fixed — 2026-12-28, on `warn-a-waiver-that-waives-nothing`, by [plan 1094](../../plans/completed/1094-a-waiver-that-waives-nothing-is-said-as-a-warning.md)
  under [ADR-028](../../../adr/028-a-waiver-comment-that-waives-nothing-is-a-finding.md) clause 4: one comment is one finding, that it waives nothing and to remove it. Before that:
  Draft, recorded 2026-12-19 from the enforcement review of the pull request that fixed
  [bug 0815](./0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md),
  which measured it through the built `eess-ts check`. It predates that fix (stock eess 8595143 says
  the same).
- **Severity:** Low — no false green: the run is red either way, and the waiver's finding is the right
  rule's. Its message is false, and its Fix leaves a reasoned waiver that is stale.
- **Origin:** self-found · the enforcement review of the fix of
  [bug 0815](./0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
  (its finding 7).
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-28

## Symptom

The finding every waiver with no reason becomes says:

```text
This exclusion states no reason, so nothing records why the rule is waived here — and it is silently suppressing a real finding.
```

It is said whether or not the waiver suppresses anything. Measured by the review:

- `p11`: a reasonless waiver of rule A over a clean line, in a file where A has a finding elsewhere;
- `p12b`: a reasonless waiver of the rule's own id over a finding that carries another `ruleId`, so the
  waiver does not match it.

Each run prints this finding and, for the same line, the stale notice (`suppressed nothing`). Following
the Fix ("Add a reason") leaves a reasoned waiver that is still stale; the real finding, if any, stays
red.

## Reproduction

Through the built `eess-ts check`: `src/a.ts` holding `// eess-exclude demo/a` above a
clean line and a call `demo/a` bans further down. The run reports the call, the reasonless finding
above with the message above, and the stale notice for line 1.

## Root cause

`undocumented_findings` (`native/crates/eess-kernel-native/src/filters.rs`) makes a finding of every
reasonless warning of the rule's ids in the files read, before and apart from the test of what each
waiver covered (`waived`, whose `spent` knows it). Its message (`undocumented_violation`) assumes
the waiver suppressed something.

## Fix

Of the two that were open (the message says only what is known; or a reasonless waiver that waived nothing is said
once, as stale, with the remedy to delete it), the second: `with_reason_or_spent`
(`native/crates/eess-kernel-native/src/filters.rs`) leaves a waiver out of the reasonless ones where it is among the
waivers that waived nothing, so the run holds one finding for one comment. The recorded answers that held both are
decided answers under [bug 0836](../0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), whose change this is, and name this record: two scenarios of the kernel's
pool (56 and 57). A reasonless waiver over a finding is the error it was.

## Verification

- [x] Red first through `eess-ts check`: a reasonless waiver over a clean line is not said to
      suppress a real finding. Run on the released eess-ts 1.0.7 (2026-12-28): the call, this record's
      message for line 1, and the stale notice. The test:
      `packages/ts/tests/cli/a-waiver-is-judged-by-the-rule-it-names.test.ts`, "is one finding, to remove the
      comment, and is not said to suppress a real finding".
- [x] The same through eess-py, in a clean file and beside a finding (`packages/py/tests/test_waivers.py`),
      and in the kernel (`native/crates/eess-kernel-native/src/filters.rs`), with a row of
      `native/crates/eess-py-native/tests/sabotage.py` that breaks it ("one with no reason said twice").

Deferred: none
