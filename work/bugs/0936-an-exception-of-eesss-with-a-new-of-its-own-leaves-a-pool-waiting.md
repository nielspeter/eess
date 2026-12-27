# Bug 0936: an exception of eess's with a `__new__` of its own leaves a `Pool` waiting

## Status

- **State:** Draft
- **Severity:** Low — an author has to subclass one of eess's exceptions with a `__new__` that takes more than the message, and raise it in a worker. Python's own exceptions
  do the same. Nothing passes.
- **Origin:** self-found · the review of the forked process in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 82
- **Reported:** 2026-12-23

## Symptom

Raised in a worker of `multiprocessing.get_context("spawn").Pool(1)` and waited for eight seconds, on Python 3.12 and 3.14:

| the class                                                                         | the parent                                                                                                           |
| --------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| a subclass of `ArchConfigError` with an `__init__` that takes more                | catches it, whole                                                                                                    |
| a subclass of `ArchConfigError` with a `__new__` that takes more than the message | waits: `TypeError: Mine.__new__() missing 1 required positional argument` in the pool's own thread                   |
| the same of `Exception`, with nothing of eess's in it                             | waits, with the same words                                                                                           |
| a subclass of `ArchConfigError` and of `OSError`                                  | catches it, its message empty                                                                                        |
| a subclass of `eess_binding.Declined` that takes other arguments                  | waits: `D.__init__() takes 2 positional arguments but 3 were given`, for it is made again from `reason` and `detail` |

## Root cause

`_again()` (`packages/py/src/eess_py/_refusals.py`) makes the exception by `kind.__new__(kind, *args)`, with the message it has. A `__new__` of the author's takes something else.

## Fix

Not built. `BaseException.__new__(kind)` and then `made.args = args` made both of the subclasses that the review tried the same again, and is refused for one that is also an
`OSError`, which comes back without its message today.

## A second thing the review measured, and which stays

The refusal of a forked process ([bug 0887](./fixed/0887-a-child-forked-while-another-thread-judges-can-hang.md)) is wider than the hang. In a child of a process whose threads
had started, with the refusal taken off, an eess-py rule and a request of the kernel's were judged, and only an eess-md corpus waited; beside a judging thread, 60 of 60 children judged a
project of their own and 60 of 60 a corpus of their own, and 1 of 60 waited on its parent's engine. Refusing by dialect would be exact, and would stand on more reading of each engine than
one flag does. It is kept as wide as it is (decided 2026-12-23), and the refusal says that a rule _could_ wait.

## Verification

- [ ] The two subclasses, raised in a worker, are what the parent catches: `packages/py/tests/test_forked.py`, red before the fix.
