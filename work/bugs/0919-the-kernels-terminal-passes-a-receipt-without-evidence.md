# Bug 0919: the kernel's `terminal` passes a receipt without evidence

## Status

- **State:** Draft
- **Severity:** Medium — a verdict that rests on nothing is a pass, which
  [ADR-014](../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md) forbids "on every path". No host sends such a
  receipt today: TypeScript's builders make the evidence as they judge, and the runtime of the Python packages refuses a
  receipt that lacks it before it asks. A host written tomorrow, or a dialect's engine that misspells a key, has nothing behind it.
- **Origin:** self-found · the second review of the design of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  task 82, its finding 16
- **Reported:** 2026-12-23

## Symptom

The request `{"op": "terminal", "receipt": …}` with no finding, asked of the library itself:

| `evidence`                          | `check`, `warn` and `violations` |
| ----------------------------------- | -------------------------------- |
| absent, or `null`                   | pass                             |
| `{}`                                | pass, read as `examined: 0`      |
| `{"examined": 0}`, nothing declared | pass                             |
| `{"examined": -1}`                  | pass                             |
| `{"examined": 3}`                   | pass, rightly                    |
| `{"examined": null}`, `"3"`         | declined (`operation-not-read`)  |

The four in the middle should each be the finding the emitters make of them ("this verdict arrived with no evidence of what was
examined"), unsuppressable. The comment at the head of `native/crates/eess-seam/src/kernel.rs` says as much of `null`: "a bare
array, which the evidence gate refuses".

## Reproduction

```python
import json, eess_binding

request = {"version": "eess-plan/1", "dialect": "eess", "op": "terminal", "cwd": "/", "terminal": "check",
           "receipt": {"violations": []}, "rule": {"describe": "x should hold", "exclusions": []}}
print(eess_binding.Engine().judge(json.dumps(request)))  # "threw": null
```

## Root cause

`execute_check` (`native/crates/eess-kernel-native/src/terminal.rs`) returns as soon as no finding is left, before the receipt
reaches `report_violations_with`, where the evidence gate stands (`evidence_gate`, `native/crates/eess-kernel-native/src/report.rs`).
A receipt with a finding goes through the gate and one without does not, which is the one it is for. `execute_warn_receipt` and the
arm `violations` do not ask it at all.

## Fix

Not built. The gate is asked of the receipt as the `terminal` reads it, before the filters, so that an emitter's finding is among
those no `.excluding()` waives. What a rule whose findings are all excluded answers is a pass still, for it examined something. The
gate's `Appended` for `declared_empty` with elements examined is the terminal's own finding already
(`native/crates/eess-kernel-native/src/terminal.rs`, `evidenced`), so a test holds that it is said once.

## Verification

- [ ] Each row of the table above, asked through the seam for `check`, `warn` and `violations`, red before the fix.
- [ ] No recorded answer of any dialect changed.
