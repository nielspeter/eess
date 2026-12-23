# Bug 0887: a child forked while another thread judges can hang

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low. A hang, never a pass. It takes a fork of a process that is judging on another thread, or that has judged a large eess-md corpus. `fork` is `multiprocessing`'s
  default on Linux up to Python 3.13.
- **Origin:** self-found · the review of task 84 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 9
- **Reported:** 2026-12-22

## Symptom

A fork copies the memory and one thread. Python 3.12, on the fixed build of task 84, each child given 8 s:

| the child judges                                                                         | hung    |
| ---------------------------------------------------------------------------------------- | ------- |
| the eess-py `Project` that another thread of the parent was judging when it forked       | 5 of 12 |
| a `Project` of its own                                                                   | 0 of 6  |
| the project its parent had judged, no other thread judging (3.12 and 3.14)               | 0 of 6  |
| an eess-md corpus, once the parent had judged one large enough for the library's threads | 2 of 2  |

The last is the same on an engine the child makes itself.

## Root cause

Two things that a fork leaves behind. A handle marked as judging, or a lock taken, by a thread the child does not have: the child waits for it to be free. And the library's pool, which
the child has in memory and none of its threads: a request handed to it is never taken.

## Fix

Undecided. For the first, a new engine in the child: `os.register_at_fork(after_in_child=…)` in the loader. For the second, that is not enough, for the pool is the process's: the library would have
to know that it runs in another process than the one that built it, and build another. By reading; neither was tried.

## Verification

- [ ] Red first: each hanging row above, in a child with a bound of time.
