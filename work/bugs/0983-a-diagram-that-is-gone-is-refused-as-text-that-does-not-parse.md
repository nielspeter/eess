# Bug 0983: a diagram that is gone when its rule is judged is refused as text that does not parse

## Status

- **State:** Draft
- **Severity:** Low. The rule fails, in both languages, and what it says sends the reader to the diagram's syntax.
- **Origin:** self-found · the enforcement review of pull request #439, its small finding 2, for task 82 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-23

## Symptom

```python
rule = classes(diagram("m/a.mmd")).should().not_exist()
os.remove("m/a.mmd")
rule.check()
```

```text
Refused … (rule-kind-not-ported): the diagram does not parse: lexer:1:2 unexpected character …
```

TypeScript says the same text as an `ArchConfigError`. Nothing says that the file is gone.

## Root cause

`diagram()` takes a path or a diagram's own text. The question which of the two it was is asked again as the rule is judged, and the answer for a path with no file is "text".

## Fix

Not built. `diagram()` knows which it was as it is called, so the plan can say it, and a path with no file is refused by that path.

## Verification

- [ ] The rule above says that `m/a.mmd` is not there, from both languages.
