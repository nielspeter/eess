# Bug 0953: a finding handed back to nobody passes

## Status

- **State:** Draft
- **Severity:** Medium — a rule file whose author wrote `report="return"`, or `.violations()`, and did nothing with what came back is green over a rule that fails. He asked for the
  findings and dropped them, which the documentation of both says is his to act on. Both languages do the same.
- **Origin:** self-found · the review of task 82's presets in [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), its small finding 1
- **Reported:** 2026-12-23

## Symptom

Over an ADR with an impossible tier and a document with two broken links:

```python
adr_enforcement(corpus(roots=["adr/**"]), report="return")
links(corpus(roots=["docs/**"])).should().resolve().violations()
RULES = [docs(corpus(roots=["docs/**"])).should().have_title().rule(id="docs/titles")]
```

`eess check` says `✓ eess — 1 rule across 1 file · 0 failing` and exits 0. The same file in TypeScript (`{ report: 'return' }`, `.violations()`): `✓ eess-ts — 1 rule across 1 file · 0
failing`, exit 0. In `RULES`, or spread into it, what is handed back is refused, for it is no rule.

## Root cause

What is handed back is a value like any other, and nothing asks whether it was read.

A rule that is written and left with no terminal is refused in Python where it is written ([bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)): the text says that
nothing can judge it (`left()` in `packages/core/python/src/eess/_written.py`). The same question does not settle this one. A step alone does nothing, so no author means it; a
terminal alone may be there for what it raises. Of the seven statements in eess's own Python tests that are a bare `.violations()`, four stand in `with pytest.raises(…)` and none
drops a finding by mistake.

## Fix

Not built. Two ways to weigh:

- Refuse the bare statement only at the top of a file that `eess check` loads, where nothing catches what is raised. It says nothing of a test function.
- Let the run count what was handed back as a rule file was loaded, and say it beside the summary, in both languages. It is no verdict, so it cannot be wrong about what the author did
  with the findings.

## Verification

- [ ] The rule file above is not a silent green in either language.
- [ ] `with pytest.raises(ArchConfigError): rule.violations()` stays as it is.
