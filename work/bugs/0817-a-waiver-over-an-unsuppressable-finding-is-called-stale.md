# Bug 0817: a waiver over an unsuppressable finding is called stale

## Status

- **State:** Draft — found building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 44 (eess-py's
  waivers), measured through eess-py; the notice is the kernel's, for every dialect.
- **Severity:** Low — the finding still fails the build; the notice beside it sends the author the
  wrong way. [Bug 0487](./0487-an-exclusion-refused-by-an-unsuppressable-finding-is-called-stale.md)'s
  defect, on the comment's path rather than `.excluding()`'s.
- **Origin:** self-found · building [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), task 44, on a trial project
  whose three failing rules were each a cause on one line, which the author waived
- **Reported:** 2026-12-19

## Symptom

A waiver on the line above a finding that bypasses the filters (a cause, [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md); a configuration
finding) waives nothing, rightly, and the kernel says of it that it "suppressed nothing. It may be
stale, or out of reach". It is neither: it reached a finding that no waiver may suppress.

## Reproduction

`app/a.py`:

```python
import importlib


def load(name):
    # eess-exclude app/no-os: the name is one of ours, given by the caller
    return importlib.import_module(name)
```

with `RULES = [modules(project()).that().reside_in("app/**").should().not_import(modules_named("os")).rule(id="app/no-os")]`,
run by `eess check` from eess-py built on task 44's branch:

```text
[eess] Exclusion comment for 'app/no-os' at …/app/a.py:5 suppressed nothing. It may be stale, or out of reach: a single-line directive covers only the NEXT line. eess-exclude-start/-end covers a region instead.
…
  what `importlib.import_module` imports is not known: it imports a module by name when it runs; …
  app/a.py:6 — app.a
```

## Root cause

`waive_by_comment` (`native/crates/eess-kernel-native/src/filters.rs`) keeps a finding that bypasses
the filters before it tests any waiver against it, so no waiver is marked as reaching it, and
`stale_said` then calls every waiver of the rule that reached nothing stale.

## Fix

As [bug 0487](./0487-an-exclusion-refused-by-an-unsuppressable-finding-is-called-stale.md) asks of
`.excluding()`: a waiver that covers only findings no waiver may suppress is said to be refused, with
why, and never stale. One fix for both paths is likely.

## Verification

- [ ] Red first, through a dialect's public entry point: a waiver over a cause is not called stale,
      and is said to be refused.
