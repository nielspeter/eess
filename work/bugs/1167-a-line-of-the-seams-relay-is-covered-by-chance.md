# Bug 1167: a line of the seam's relay is covered by chance

## Status

- **State:** Draft
- **Severity:** Low. Nothing about eess's verdicts is wrong. The coverage of `eess-seam` moves by one line, 0.02 points, where the ratchet allows 0.1.
- **Origin:** self-found · the first run of the coverage divided over four machines, pull request #530
- **Reported:** 2026-12-29

## Symptom

`eess-seam` had 3596 of 4083 lines covered in that run. All eight undivided runs that were read of those 4083 lines, the last of them over the same crates, had 3597.

## Root cause

The line is `native/crates/eess-seam/src/relay.rs:165`: the arm of `waited` where a thread of the pool, with no other work, has slept its millisecond (`POLL`) and the host has not
answered yet. No test decides that a host takes longer than that. The tests that reach the wait have hosts that answer in about that time, so whether the arm runs is the scheduler's
choice. It is a race in the tests, and only in what they cover: none of them can fail by it.

In the divided run the wait was entered 34 times, and the host answered within the millisecond each time.

**How it was named.** No run keeps its report, so there is no undivided list of lines to compare with. The executables of the divided run were run again, 40 times each on four processors.
Of the 487 lines that run missed, one was covered in any of these runs, and it is this one:

| test executable                      | runs that cover line 165 |
| ------------------------------------ | -----------------------: |
| the crate's own tests (`src/lib.rs`) |                 24 of 40 |
| `tests/threads.rs`                   |                 14 of 40 |

`tests/seam` reaches it too. It could not be counted: most of its tests read files at the path the executable was built at.

**Not the division.** The same executables, unchanged, cover the line in one run and miss it in the next. An undivided run can miss it as well.

`eess-md-native` moves by a line in the same way, 30010 or 30011 of 34459 in two undivided runs of the same crates. Which line that is was not looked into.

## Fix

Not made. A test of `relay.rs` whose host, asked from a pool, answers only after several times `POLL` runs the arm every time.

## Verification

- [ ] The new test covers line 165 in each of 40 runs of the crate's own tests
