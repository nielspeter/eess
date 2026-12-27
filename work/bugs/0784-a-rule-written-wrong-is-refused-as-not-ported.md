# Bug 0784: a rule written wrong is refused as `rule-kind-not-ported`

## Status

- **State:** Draft
- **Severity:** Low. The refusal is right and fails the run; its name says eess cannot do this yet, where the rule is written wrong.
- **Origin:** review · the enforcement and customer reviews of tasks 97, 56 and 57 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md) (R3, F4)
- **Reported:** 2026-12-18
- **Scope:** rooted in the kernel (a code on the kernel's `Stopped::Refused`, which the seam's refusal names; every host names a refusal `rule-kind-not-ported`), so it is to be fixed there, for every host, not in eess-py alone: the audit of eess-py against the family (2026-12-18), recorded in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section I.

## Symptom

`not_import("apps/**")`, a text where a target is made, and a member folder that is a link, are each refused as `eess-native declined rule "…" (rule-kind-not-ported): …`. The detail is right; the name tells the author eess lacks the feature.

## Root cause

eess-py's host names every `{"judged": false}` answer of the engine `rule-kind-not-ported` (`eess_py._runtime._judged`), as eess-ts names its dialects' refusals: the engine's answer carries a reason in words and no name from [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 5's list.

## Fix

Not designed: the engine names the reason of a refusal from the closed list (a plan the dialect does not read is not a kind not ported), and the host raises it by that name; the list is [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md)'s to extend.

## Verification

- [ ] A test that reproduces the symptom is red, then green
