# Bug 0879: on Python 3.12 a daemon thread inside a function aborts the exit

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low. The process ends with a signal after its work is done, so its exit code is not 0: a red for no reason, never
  a pass. Only on Python 3.12, and only where the process exits while a daemon thread is inside a function the engine called.
- **Origin:** self-found, building task 84 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Reported:** 2026-12-22

## Symptom

```text
Fatal Python error: PyGILState_Release: thread state 0x74bc6e0 must be current when releasing
Python runtime state: finalizing
```

## Reproduction

A daemon thread calls `eess_binding.Engine.judge_with` over and over with a function that sleeps 50 ms, and the main thread
returns. How often the process ended with a signal:

| Python | inside the function | inside `judge`, with no function |
| ------ | ------------------- | -------------------------------- |
| 3.12   | 8 of 10             | 0 of 5                           |
| 3.13   | 0 of 5              | 0 of 5                           |
| 3.14   | 0 of 5              | 0 of 5                           |
| 3.15   | 0 of 5              | 0 of 5                           |

## Root cause

Not established. By reading: at exit Python 3.12 ends a daemon thread where it next asks for the interpreter, here below the
engine's Rust frames, and PyO3 then gives back a thread state that is not current. Later Pythons did not end so in these runs.

## Fix

Undecided. To find out first: whether PyO3 has a way for it, or it is the interpreter's and is documented where
`judge_with` is.

## Verification

- [ ] The reproduction on 3.12, 20 times, ends with 0 each time; or the limit is said in `judge_with`'s documentation.
