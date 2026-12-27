# Bug 0885: a handle made for a function is kept until the engine goes

## Status

- **State:** Draft. Measured; not built.
- **Severity:** Low. Memory, never an answer.
- **Origin:** self-found · the review of task 84 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 7
- **Reported:** 2026-12-22

## Symptom

A request made while every handle of an `eess_binding.Engine` is inside a function gets one more handle, which keeps what it reads and is never let go
before the engine is. Each holds a copy of its own:

| what                                                                                                                    | memory                         |
| ----------------------------------------------------------------------------------------------------------------------- | ------------------------------ |
| a handle that read nothing                                                                                              | about 30 kB                    |
| one that read an eess-py project of 150 files (3.5 MB of source)                                                        | 130 MB                         |
| nine that hold an eess-md corpus of 81 MB each                                                                          | 630 MB, also a request later   |
| 50 threads inside functions at once, each judging the same project                                                      | 163 MB → 349 MB, not 50 copies |
| an eess-py rule over Django's package (909 files, 5.9 MB of source), whose function judges a rule of the project itself | 184 MB → 312 MB                |

There are as many as were inside functions at once, at the most. One thread adds at most 16 since task 84's fix (`DEEPEST` in
`native/crates/eess-seam/src/handles.rs`); threads add one each. With task 58, functions inside a project's own rules hold a copy each.

`clear()` did not give the memory back either: 634 MB were still held after it. It does since task 84's fix, which gives each handle's memory back to the
system as it is cleared: 11 MB.

## Reproduction

`mem.py` of the review: a corpus of 3,000 documents loaded and judged on one engine, then the same eight deep inside functions, and the process's resident size read.

## Root cause

By design (`Handles::held`): the handles are kept, so that a project is read once for each and not at every function. Nothing counts what they weigh.

## Fix

Undecided. Three ways: let the handles past the first go when no request is inside a function; bound what they weigh together, as a handle's own keeping is bounded; or
share what is read between the handles of one engine, as eess-ts's projects and eess-md's parses are shared between handles already, which would end the copies.
To be measured first on eess-py rules with functions, which come with task 58.

## Verification

- [ ] The measurement above on eess-py rules with functions, before and after.
