# Bug 0867: a kind filter with no kind selects nothing and passes

## Status

- **State:** Draft
- **Severity:** Low — no host writes one today: TypeScript, the only host that writes eess-ts rules, refuses it at the
  call. A second host that wrote it would get a pass that says nothing, so it is fixed before one does.
- **Origin:** self-found · the architecture review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  tasks 75 to 80
- **Reported:** 2026-12-22

## Symptom

`functions(project).that().satisfy(areOfKind()).should().notExist()`, sent as a plan over a project with two functions:
judged, 0 violations, 0 examined, `declaredEmpty: true`. Without the filter, `functions(project).should().notExist()`, the
same request gives a finding for each function. `areOfKind()` with a kind that is none (`'nope'`) is refused:
`'nope' is not a function kind`.

`areNotOfKind()` with no kind selects every function, so a filter an author wrote does nothing, and nothing says so.

## Root cause

`fn_eval.rs` (`native/crates/eess-ts-native/src/fn_eval.rs`) reads the kinds as a list and refuses one it does not know,
never the empty list: of kind none of nothing is no function. That at least one is given is asked only in TypeScript, by
`namedKinds` (`packages/ts/src/predicates/function.ts`), one of the argument checks
[ADR-027](../../adr/027-every-host-language-writes-every-dialect.md) clause 4 moves into the engine before a second host writes
eess-ts rules. No description says it either: a parameter is `rest`, which a host reads as none or more.

## Fix

Not built. The engine refuses both with the words TypeScript has, `name at least one kind, e.g. constructor, getter or
setter`, so every host gives the same error; `namedKinds` then has nothing of its own to say. eess-ts's other argument
checks move with it, in the plan of eess-ts's Python builders
([plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), "Out of scope").

## Verification

- [ ] The two plans above refused by eess-ts's engine, `areOfKind()` and `areNotOfKind()`, in
      `native/crates/eess-seam/tests/seam/plan_values.rs`, red before the fix.
