# Bug 0907: the kernel's filters leave out two notices of a broad exclusion that eess-ts gives

## Status

- **State:** Draft
- **Severity:** Low — no verdict differs. The author of an exclusion that is too broad is told the wrong cause, or nothing.
- **Origin:** self-found · the review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s tasks
  111 and 112
- **Reported:** 2026-12-23

## Symptom

The same exclusion in eess-py, `pattern(".")`, and in eess-ts, `/./`:

| the rule has                                          | eess-ts says                                                                                                                            | eess-py says                                                                                                     |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| a finding that it selects nothing                     | the exclusion "matched a configuration finding, which cannot be excluded … Fix the fault it names instead"                              | "Unused exclusion … It matched zero violations — it may be stale after a rename", though it matched that finding |
| two separate import cycles, and `expectAllExcluded()` | the pattern "matched 4 distinct cycle edges … silently absorbs any future cycle among the edges it matches — name each edge separately" | nothing                                                                                                          |

Both verdicts are the same in the two dialects. An exclusion of eess-py was a text until
[plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 112, and one text seldom matches two
edges; a pattern does so easily.

**Since 2026-12-29** the "Unused exclusion …" of the first row is no longer said: a rule that holds such a finding did not judge, and
says nothing of its list ([bug 1124](./fixed/1124-a-stale-exclusion-never-fails-a-rule-even-one-that-declares-all-excluded.md), [bug 0487](./fixed/0487-an-exclusion-refused-by-an-unsuppressable-finding-is-called-stale.md)). So the author is told no wrong cause. That
the exclusion was refused is still said by eess-ts alone, and the second row stands.

## Root cause

`Flavor::KERNEL` (`native/crates/eess-kernel-native/src/filters.rs`) has `note_refused` and `note_cycle_edges` off, and
`Flavor::TS` has both on. The kernel's filters are what `@nielspeter/eess` did when they were recorded, and eess-ts's own copy
had the notices. eess-md, eess-mermaid and eess-gherkin are judged with the kernel's flavor too.

## Fix

Not built. The two notices are the kernel's for every dialect, and the two members of `Flavor` go. What eess-md, eess-mermaid
and eess-gherkin then say on stderr is a decided answer where a recorded case holds it (`decided.json`, naming this record).

## Verification

- [ ] Both rules above in eess-py's `tests/test_patterns.py`, red before the fix.
- [ ] The kernel's cases of the filters, each changed answer decided by this record.
