# Bug 0889: a function that waits for another worker's rule can hang in Node

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low. A hang, never a pass. It takes two worker threads of one process and a predicate that blocks its thread (`Atomics.wait`) until the other's rule is judged; no
  rule file of eess's or of an adopter's is known to do so.
- **Origin:** self-found · split from [bug 0878](./fixed/0878-a-function-that-waits-for-another-threads-rule-can-hang-in-the-pool.md), which is fixed for Python
- **Reported:** 2026-12-22

## Symptom

Worker A judges an eess-md rule. While its predicate runs, worker B judges another, whose predicate waits until A's rule is judged. A waits for nothing of B's. Neither ended in 6 of 10 runs, with a corpus judged first in
each so that the library's pool is built.

## Root cause

As in [bug 0878](./fixed/0878-a-function-that-waits-for-another-threads-rule-can-hang-in-the-pool.md): a thread of the pool that waits for an answer takes the other worker's request on top of the one that waits.

The worse form of that cause, two threads whose functions only judge, does not reach Node: each worker has handles of its own, so no function waits for a handle that another
worker holds.

## Fix

Python's: `Waits::Apart` for Node's requests too (`native/crates/eess-seam/src/lib.rs`), one word at each of its doors. Not done, for its cost to eess-ts's and eess-md's users is not measured, and eess's own
`check:crossval` peaked 12 MB higher when it was judged outside the pool (finding 6036). In Python it cost an eess-md rule of four documents 0.14 ms of CPU a request.

## Verification

- [ ] The measurement: `check:crossval`, eess-md's suite and a nested rule, their time, CPU and peak, in the pool and apart.
- [ ] Red first: the two workers above, 10 runs, each with a bound of time.
