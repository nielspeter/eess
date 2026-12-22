# Bug 0878: a function that waits for another thread's rule can hang in the pool

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low. A hang, never a pass, and only where the function of one rule waits for another rule to be judged on
  another thread, and both are judged in the library's pool (eess-md's and eess-crossvalidate's, once it is built).
  eess-py's, eess-ts's and the kernel's rules are not judged there.
- **Origin:** self-found, building task 84 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Reported:** 2026-12-22

## Symptom

Thread A judges an eess-md rule with two functions of the caller's. While its first one runs, thread B judges another, whose
function waits until A's rule is judged. Nothing in that is a circle: A waits for nothing of B's. In 7 of 14 runs neither
rule ended.

## Reproduction

`eess_binding.Engine(threads=2)`, a corpus of 64 documents judged once so that the pool is built, and then A's first function
starts B and waits only until B's function has begun. The same through `eess_seam::Engine` in Rust, or from two worker
threads of Node, by reading; only Python was run.

## Root cause

`waited` in `native/crates/eess-seam/src/relay.rs`: a thread of the pool that waits for a host's answer takes the pool's other
work meanwhile, for a function may itself judge in the same pool, whose every thread may be waiting. The request it takes runs
on top of the one that waits. If it takes B's, A's cannot go on when its answer comes, before B's is judged, and B's waits for A.
Where the pool's other thread takes B's, both end.

## Fix

A request with a host is judged on a thread that takes no other: a thread of its own (`relay::judged_on`, as eess-py's), its
parallel parts asking the pool for threads by their work (`eess_kernel::pool::judging_in`), as eess-ts's do on the calling
thread. To be measured first: what a thread for each such request costs eess-md, and its peak memory, for which it was put in
the pool (finding 6036).

## Verification

- [ ] Red first: the reproduction in `native/crates/eess-seam-python/tests/test_host_calls.py`, 20 times, each with its bound of time.
- [ ] `eess-seam`'s tests of the pool and of its threads unchanged and green.
