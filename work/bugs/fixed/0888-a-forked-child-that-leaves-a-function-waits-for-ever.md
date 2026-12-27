# Bug 0888: a forked child that leaves a function waits for ever

## Status

- **State:** Fixed — 2026-12-23, by task 82 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch `eess-py-forked`.
- **Severity:** Low. A hang of the child, never a pass. `multiprocessing`'s children do not meet it: they end inside the function, by `os._exit`.
- **Origin:** self-found · the review of task 84 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 9
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-23

## Symptom

A rule's function calls `os.fork()`, and the child leaves the function, by `sys.exit()` or by returning. Where the rule is judged on a thread of its own, the child waits for that thread, which it does not have:
3 of 3 hung for an eess-md rule with the library's pool built. A rule judged on the calling thread is not touched (the kernel's, and eess-md's before the pool is built: 0 of 3).

By reading, every eess-py rule with a function of the author's will be on this path once task 58 gives it one, for eess-py's engine always judges on a thread of its own.

## Reproduction

`fork.py exit` of the review, and the same with a corpus of 64 documents judged first. Python 3.12, 8 s for each child.

## Root cause

`relay::judged_on` (`native/crates/eess-seam/src/relay.rs`) waits for the thread it started when the host's function is done, as it must: the thread reads what the caller lent it.

## Fix

`judge_with` notes which process asked. A function that ends in another one, by returning, `sys.exit()` or an exception, ends
that process there: one sentence on stderr and the exit code 70 (`os._exit`). Python's own way out would run the parent's exit
handlers and write what the parent has not yet written.

This holds for a rule judged on the calling thread too, whose child did not hang: it went on in its parent's request, and
which of the two a rule is judged on is not the author's to know.

A child that ends inside the function, by `os._exit()` or as `multiprocessing`'s do, ends as before.

## Verification

- [x] A child that leaves the function it was forked in ends with exit code 70 and one sentence on stderr, whichever thread the
      rule was judged on, and one that ends itself inside it ends as before: `native/crates/eess-seam-python/tests/test_forked.py`.
- [x] Red without it: a child that goes on, and one that ends with exit code 0.
