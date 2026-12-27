# Bug 0886: a handle that faulted stays first in line

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-faulted-handle`, for task 58 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Severity:** Low. Red, never a pass, and only after the engine has already failed on a request.
- **Origin:** self-found · the review of task 84 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 8
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-23

## Symptom

An engine that panicked on a request answers every later one of its handle with the earlier panic ([ADR-025](../../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's fault; `earlier-panic`), for what it holds may be
half-written. `eess_binding.Engine` has several handles, and gives a request the first that is free. So after one panic every later rule judged outside a function is
answered `earlier-panic`, and one judged inside a function, on another handle, is judged. With one handle, as before task 84, every later rule was answered so.

eess's Node host lets a handle that faulted go and makes a new one (`dropFaulted` in `packages/core/src/native-seam.ts`), so one rule's fault is that rule's.

## Reproduction

`a_function_that_panics_frees_its_handle` in `native/crates/eess-seam/src/handles.rs` held the answer of then: the request after the panic got it again, and no handle was made.

## Root cause

`Handles::freed` marks a handle free whatever its engine came to, and nothing asks it whether it has faulted.

## Fix

A handle whose engine faulted has a new one when its request is answered, in the same step as it becomes free (`Handles::freed`), so no other request meets the
faulted one. What the engine held goes with it: the project is read again by the next rule, what was loaded by name is loaded again by who needs it, and the run's reporting state on that
handle is lost, as Node's host loses it (`dropFaulted`). For eess-py nothing of the last is lost, for its rules hand back what was waived with each answer
(`eess_py._cli`), and the run is red by the rule that faulted.

An engine by itself (`eess_seam::Engine`, and so Node's binding) still answers `earlier-panic`: there the host drops it.

## Verification

- [x] Red first: `a_fault_is_its_own_requests`, in place of the test above. The request after the panic is judged as the one before it, on one handle, in the same pool of threads.
      Before the fix it was answered `earlier-panic`. A rule over the corpus that the faulted engine held is refused by name, never judged as an empty one.
- [x] `a_fault_takes_nothing_from_another_handle`: a panic inside a function leaves the outer request's handle, and the corpus on it, as they were.
- [x] Two sabotage rows: a faulted engine kept, and one let go that did not fault.
