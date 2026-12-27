# Bug 0887: a child forked while another thread judges can hang

## Status

- **State:** Fixed — 2026-12-23, by task 82 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), on the branch `eess-py-forked`.
- **Severity:** Low. A hang, never a pass. It takes a fork of a process that is judging on another thread, or that has judged a large eess-md corpus. `fork` is `multiprocessing`'s
  default on Linux up to Python 3.13.
- **Origin:** self-found · the review of task 84 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 9
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-23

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

The child is told, and does not wait. A fork copies one thread, so the loader (`eess_binding`) asks at the fork what was
left behind, by `os.register_at_fork(after_in_child=…)`:

- the library had started threads that stay: `threads_started()`, new beside `version()`, which every pool the library
  keeps is built through (`eess_kernel::pool::kept`: the judging pool, and eess-ts's pool for reading projects). A part that
  an engine asks for where it names no pool runs in rayon's global one, and says so at the same door (`of_rayon`): eess-py,
  eess-mermaid, eess-gherkin and eess-crossvalidate have no other way to a thread;
- a request, or a `clear()`, was in the library at the fork: the loader keeps a set of the calls that are. One that a
  signal's handler interrupts is taken out as well: before, 252 of 30,000 interrupted calls of `judge()` stayed, and every
  later child was refused.

Then every door in the child answers `{"declined": "forked-process", …}` at once, with what to do instead. **Any other
child judges**, as it did: an eess-py project its parent had judged, or a small eess-md corpus.

A pool of the child's own was left out: another thread's lock would still be held.

**The hang would have moved to the parent.** `multiprocessing.Pool` makes the worker's exception again from its message
alone, which eess's exceptions did not take, and then waits for ever; `ProcessPoolExecutor` said that the pool broke. A rule
that failed in a worker did the same with `spawn`. Every exception of eess's now comes out of a worker as it was raised.

## Verification

- [x] A child forked while another thread judges or clears, and one forked after the library started its threads, is refused
      by name (`forked-process`), and one forked where neither holds judges, beside a thread that makes engines too; and what
      the refusal says to write instead (`get_context("spawn")`, `set_start_method("spawn")`, pytest-xdist, the first process)
      judges, on Python 3.12 and 3.14: `native/crates/eess-seam-python/tests/test_forked.py`, each
      case in a process of its own, on Python 3.12 here and in CI on each platform.
- [x] What a rule raises in a worker is what its parent catches, with `Pool` and `ProcessPoolExecutor`, by `fork` and by `spawn`
      (`packages/py/tests/test_forked.py`). Red with Python's own pickling put back: with `Pool` the parent waited past the test's
      120 seconds, by `spawn` too, and with `ProcessPoolExecutor` it was told that the pool broke.
- [x] Each branch broken by hand is red: twenty changes in Python, two of which the review of this fix found that no test held
      (a child forked beside `clear()`, of which 16 of 40 waited, and `judge_texts_with`), and in Rust the eight `pool:` rows of
      the sabotage matrix. One of the eight is the slip that the flag alone could not tell: a part asked for in eess-py's own
      reading of its files, in rayon's global pool.
