# Bug 0888: a forked child that leaves a function waits for ever

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low. A hang of the child, never a pass. `multiprocessing`'s children do not meet it: they end inside the function, by `os._exit`.
- **Origin:** self-found · the review of task 84 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 9
- **Reported:** 2026-12-22

## Symptom

A rule's function calls `os.fork()`, and the child leaves the function, by `sys.exit()` or by returning. Where the rule is judged on a thread of its own, the child waits for that thread, which it does not have:
3 of 3 hung for an eess-md rule with the library's pool built. A rule judged on the calling thread is not touched (the kernel's, and eess-md's before the pool is built: 0 of 3).

By reading, every eess-py rule with a function of the author's will be on this path once task 58 gives it one, for eess-py's engine always judges on a thread of its own.

## Reproduction

`fork.py exit` of the review, and the same with a corpus of 64 documents judged first. Python 3.12, 8 s for each child.

## Root cause

`relay::judged_on` (`native/crates/eess-seam/src/relay.rs`) waits for the thread it started when the host's function is done, as it must: the thread reads what the caller lent it.

## Fix

Undecided, and it comes due with task 58. The process that asked is known when the request begins, so a function that returns in another process can be told so, before anything waits: the child then
ends with a sentence that says what happened. By reading; not tried.

## Verification

- [ ] Red first: an eess-py rule whose function forks and leaves by `sys.exit(0)`, the child given a bound of time.
