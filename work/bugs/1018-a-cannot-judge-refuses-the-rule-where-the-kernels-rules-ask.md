# Bug 1018: A "cannot judge" refuses the rule where the kernel's rules ask a function

## Status

- **State:** Draft
- **Severity:** Low. The rule is refused by name (`cannot-judge-not-taken`), never passed; the author loses the finding at the one element, which eess-py and eess-md's filters give.
- **Origin:** self-found · building task 85 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-25

## Symptom

```python
def tagged(scenario: GherkinScenario) -> bool:
    if scenario.keyword == "Example":
        raise CannotJudge("an example's tags are its outline's")
    return bool(scenario.tags)

scenarios(features(roots=["specs/**"])).that().satisfy(define_predicate("are tagged", tagged)).should().have_unique_titles().check()
# ArchConfigError: the predicate "are tagged" (`tagged`) raised CannotJudge("…"), and where it is asked here the engine has no finding to make of that …
```

The same holds of a rule over a diagram's classes, and of a condition of the author's in eess-md (`evaluate` answers findings alone).

## Root cause

The kernel's rule over a dialect's elements (`native/crates/eess-kernel-native/src/recorded_rule.rs`) reads a `test` as one
boolean for each element, and a value that is none as "not admitted". It has no answer that says why an element could not be
judged, as eess-md's `test` and eess-py's have ([ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md)). So Python's dispatcher refuses the rule there instead of answering what would be read as "no".

## Fix

Not built. `recorded_rule.rs` takes a list of causes for an element, as eess-md's engine does, and makes each the unsuppressable finding of [ADR-021](../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md); an `evaluate` gains the same beside its findings.

## Verification

- [ ] The rule above fails with the author's sentence at the example, which no exclusion waives, from eess-gherkin and eess-mermaid, and from a condition of eess-md's.
