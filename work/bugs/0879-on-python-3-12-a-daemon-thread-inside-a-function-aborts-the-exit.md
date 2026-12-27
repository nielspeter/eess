# Bug 0879: on Python 3.12 a daemon thread inside a function aborts the exit

## Status

- **State:** Parked — no safe code of ours can stop it, so it is a line in `judge_with`'s documentation. What would reopen it: a
  release of PyO3 whose guard is safe under a forced unwind, or an adopter whose runs it turns red.
- **Severity:** Low. The process ends with a signal after its work is done, so its exit code is not 0: a red for no reason, never
  a pass. Only on Python 3.12 of those tried, and only where the process exits while a daemon thread is inside a function of the author's that the
  library called.
- **Origin:** self-found, building task 84 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md); its cause and its
  width by the review of that task.
- **Reported:** 2026-12-22

## Symptom

```text
Fatal Python error: PyGILState_Release: thread state 0x74bc6e0 must be current when releasing
Python runtime state: finalizing
```

Or SIGSEGV, or `FATAL: exception not rethrown`.

## Reproduction

A daemon thread calls `eess_binding.Engine.judge_with` over and over with a function that sleeps 50 ms, and the main thread
returns. How often the process ended with a signal:

| Python | inside the function | inside `judge`, with no function |
| ------ | ------------------- | -------------------------------- |
| 3.12   | 8 of 10             | 0 of 5                           |
| 3.13   | 0 of 5              | 0 of 5                           |
| 3.14   | 0 of 5              | 0 of 5                           |
| 3.15   | 0 of 5              | 0 of 5                           |

It is not `judge_with`'s alone, and older than it: `eess_binding.Predicates` calls the author's functions too, and ended so in 5 of 5
runs on the branch before task 84 and 6 of 6 after.

What a test run makes of it, on 3.12 (the review):

| run                                                        | result                                            |
| ---------------------------------------------------------- | ------------------------------------------------- |
| pytest, a green test that leaves such a thread running     | exit 139 in 5 of 5, after "2 passed"              |
| the same with `-n 2` (xdist)                               | exit 0 in 5 of 5; a worker prints the fatal error |
| `pytest-timeout`, by signal and by thread, and with `-n 2` | the timeout's own exit 1, 15 of 15                |

## Root cause

Seen in gdb. When Python 3.12 is finishing, a daemon thread that next asks for the interpreter is ended there: `take_gil` calls
`PyThread_exit_thread`, and that `pthread_exit`, which unwinds the thread's stack by force, through the engine's Rust frames too. PyO3's guard
is dropped on the way and calls `PyGILState_Release` with no thread state current, which is the fatal error. 3.13.16 and 3.14.8 do not unwind:
they hang the thread where it asks (`PyThread_hang_thread`), so nothing of ours runs. 3.15.0 ended well in every run and was not
traced. An older 3.13 may differ, and was not tried.

## Fix

None in our code: the unwinding is the C library's, through frames that no safe code of ours can guard. It takes a daemon thread left inside a
rule's function as the process exits, so the way out is the author's, and `judge_with`'s documentation says it
(`native/crates/eess-seam-python/python/eess_binding/__init__.py`): join the thread, or have the function return, first.

## Verification

- [ ] If it is reopened: the reproduction on 3.12, 20 times, ends with 0 each time.
- [x] The limit is said in `judge_with`'s documentation, with the Python it holds for and that `Predicates.run` is the same.
