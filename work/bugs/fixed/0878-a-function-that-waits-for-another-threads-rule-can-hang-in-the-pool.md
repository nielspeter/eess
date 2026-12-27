# Bug 0878: a function that waits for another thread's rule can hang in the pool

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-callbacks`, for Python, the host it was seen from: a request that
  has functions of its caller's is judged on a thread that takes no other. From Node's worker threads the same hang stays, in
  a record of its own ([bug 0889](../0889-a-function-that-waits-for-another-workers-rule-can-hang-in-node.md)).
- **Severity:** Low. A hang, never a pass, and only where the function of one rule waits for another rule to be judged on
  another thread, and both are judged in the library's pool: eess-md's and eess-crossvalidate's once it is built, and the
  kernel's, eess-gherkin's and eess-mermaid's as Python writes them.
- **Origin:** self-found, building task 84 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

## Symptom

Thread A judges an eess-md rule with a function of the caller's. While it runs, thread B judges another, whose
function waits until A's rule is judged. Nothing in that is a circle: A waits for nothing of B's. In 7 of 14 runs neither
rule ended. The review of task 84 found the kernel's rule doing the same, 3 of 10 and 4 of 8 (5 of 8 when it was run again), and a
worse form of the same cause, which needs no function that waits: two threads whose functions each judge one more rule.

## Reproduction

`eess_binding.Engine`, a corpus of 64 documents judged once so that the pool is built, and then A's function starts B and waits
only until B's function has begun: `test_a_function_waits_until_another_threads_rule_is_judged` in
`native/crates/eess-seam-python/tests/test_host_calls.py`, twenty rounds. Before the fix it hung in 3 of 3 runs.

## Root cause

`waited` in `native/crates/eess-seam/src/relay.rs`: a thread of the pool that waits for a host's answer takes the pool's other
work meanwhile, for a function may itself judge in the same pool, whose every thread may be waiting. The request it takes runs
on top of the one that waits. If it takes B's, A's cannot go on when its answer comes, before B's is judged, and B's waits for A.
Where the pool's other thread takes B's, both end.

## Fix

A request that Python's handles ask (`Waits::Apart` in `native/crates/eess-seam/src/lib.rs`), where it has functions and its place is the
pool, is judged on a thread of its own (`relay::judged_on`, as eess-py's), its parallel parts asking the pool for threads by their work
(`eess_kernel::pool::judging_in`). The kernel's, eess-gherkin's and eess-mermaid's requests are judged on the calling thread however they are written.

**What it costs**, an eess-md rule of four documents with a function, the pool built, at a load of 34: 0.13 ms of CPU a request before and 0.27 ms after,
0.2 ms and about 1.3 ms of time, and 3 MB more at the peak. Node's requests stay in the pool for that reason: what it costs its users
was not measured.

## Verification

- [x] Red first: the reproduction in `native/crates/eess-seam-python/tests/test_host_calls.py`, 20 rounds, the process ended after its bound of time; 3 of 3
      red before, and green after, on Python 3.12, 3.13, 3.14 and 3.15.
- [x] The other form, made certain in a pool of one thread: `two_threads_whose_functions_judge_are_both_answered` in `native/crates/eess-seam/src/handles.rs`, with its sabotage row.
- [x] `eess-seam`'s tests of the pool and of its threads green. One assertion of theirs changed: where an eess-gherkin request is judged, which this moved.

Deferred: Node's worker threads → [bug 0889](../0889-a-function-that-waits-for-another-workers-rule-can-hang-in-node.md).
