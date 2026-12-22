# Bug 0837: a reasonless waiver's finding says it suppresses a real finding when it suppresses nothing

## Status

- **State:** Draft — recorded 2026-12-19 from the enforcement review of the pull request that fixed
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md),
  which measured it through the built `eess-ts check`. It predates that fix (stock eess 8595143 says
  the same).
- **Severity:** Low — no false green: the run is red either way, and the waiver's finding is the right
  rule's. Its message is false, and its Fix leaves a reasoned waiver that is stale.
- **Origin:** self-found · the enforcement review of the fix of
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
  (its finding 7).
- **Reported:** 2026-12-19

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

Not yet a test. Through the built `eess-ts check`: `src/a.ts` holding `// eess-exclude demo/a` above a
clean line and a call `demo/a` bans further down. The run reports the call, the reasonless finding
above with the message above, and the stale notice for line 1.

## Root cause

`undocumented_findings` (`native/crates/eess-kernel-native/src/filters.rs`) makes a finding of every
reasonless warning of the rule's ids in the files read, before and apart from the test of what each
waiver covered (`waived`, whose `spent` knows it). Its message (`undocumented_violation`) assumes
the waiver suppressed something.

## Fix

Not decided. Either the message says what is known (the waiver states no reason, whatever it
covers), or a reasonless waiver that waived nothing is said once, as stale, with the remedy to delete
it rather than to add a reason. The second changes which finding a run reports, so its recorded
answers are decided answers naming this record.

## Verification

- [ ] Red first through `eess-ts check`: a reasonless waiver over a clean line is not said to
      suppress a real finding.

Deferred: none
