# Bug 1029: a cycle's way is written whole, however long the cycle

## Status

- **State:** Draft. Measured, not designed: the plan's clause (a way shortened past some length, and said to be) is where the remedy comes from, and no design of it is made.
- **Severity:** Low: a cost, never a verdict, and on no real project measured. Django's 1,823 ways hold 10,306 steps, under six each. A ring of 3,000 modules, written for the measurement, writes 9,003,000 steps: a 148 MB answer, 760 MB at peak, 1.8 s.
- **Origin:** self-found · [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 121, measured by [spike 1027](../spikes/1027-where-the-time-and-the-memory-of-eess-pys-rules-go.md), 2026-12-26
- **Reported:** 2026-12-26

## Symptom

`modules(…).should().be_free_of_cycles()` over 3,000 modules that each import the next, the last importing the first:
3,000 findings, each naming all 3,000 steps of the way back.

## Root cause

`Cycles::cycle` (`native/crates/eess-py-native/src/cycles.rs:756`) pushes a step for every module of the way and joins
them. Nothing bounds the way, so the answer grows with the square of the ring.

## Fix (not designed)

Past some number of steps, the first and the last few and how many are between, in the engine and in the reference
evaluator, which writes the same way. The `cycles` set stays byte for byte where no recorded way is longer than that.

## Verification

- [ ] When fixed: a ring of 3,000 modules answers findings whose ways are each under the cap, with how many steps were left out, and a test holds it; the `cycles` set is byte for byte where no recorded way is longer.
