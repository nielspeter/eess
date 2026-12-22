# Bug 0886: a handle that faulted stays first in line

## Status

- **State:** Draft. Shown by a test of its own; not built.
- **Severity:** Low. Red, never a pass, and only after the engine has already failed on a request.
- **Origin:** self-found · the review of task 84 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its finding 8
- **Reported:** 2026-12-22

## Symptom

An engine that panicked on a request answers every later one of its handle with the earlier panic ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's fault; `earlier-panic`), for what it holds may be
half-written. `eess_binding.Engine` has several handles, and gives a request the first that is free. So after one panic every later rule judged outside a function is
answered `earlier-panic`, and one judged inside a function, on another handle, is judged. With one handle, as before task 84, every later rule was answered so.

eess's Node host lets a handle that faulted go and makes a new one (`dropFaulted` in `packages/core/src/native-seam.ts`), so one rule's fault is that rule's.

## Reproduction

`a_function_that_panics_frees_its_handle` in `native/crates/eess-seam/src/handles.rs` holds today's answer: the request after the panic gets it again, and no handle was made.

## Root cause

`Handles::freed` marks a handle free whatever its engine came to, and nothing asks it whether it has faulted.

## Fix

A handle whose engine has faulted is let go when its request is answered, and the next request that finds none free has a new one. It comes due with task 58, where a Python
author's function is on this path for the first time.

## Verification

- [ ] Red first: the test above, its second request judged.
