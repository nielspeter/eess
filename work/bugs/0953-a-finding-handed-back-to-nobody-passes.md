# Bug 0953: a finding handed back to nobody passes

## Status

- **State:** Draft
- **Severity:** Medium — a rule file whose author wrote `report="return"`, or `.violations()`, and did nothing with what came back is green over a rule that fails. He asked for the
  findings and dropped them, which the documentation of both says is his to act on. Both languages do the same.
- **Origin:** self-found · the review of task 82's presets in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its small finding 1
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

`scenario_citations_resolve(…, report="return")` at the top of a rule file is the same. Beside it stands a statement that names what a rule would be about and nothing more,
`scenarios(features(…))` or `classes(diagram(…))`: it is no rule yet and claims nothing, and `eess check` says nothing of it, while it refuses one that went on to a filter or to
`.should()`.

## Root cause

What is handed back is a value like any other, and nothing asks whether it was read.

A rule that is written and left with no terminal is refused in Python where it is written ([bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md)): the text says that
nothing can judge it (`left()` in `packages/core/python/src/eess/_written.py`). The same question does not settle this one. A step alone does nothing, so no author means it; a
terminal alone may be there for what it raises. Of the seven statements in eess's own Python tests that are a bare `.violations()`, four stand in `with pytest.raises(…)` and none
drops a finding by mistake.

## Fix

Not built. The way to go, in Python: refuse the statement where it is written, as [bug 0873](./fixed/0873-eess-py-says-nothing-of-a-rule-never-judged.md) refuses a rule left with no
terminal, wherever it stands but inside a `with` or a `try`. There the text is certain again: what is handed back goes to nobody, and nobody waits for what is raised.

- `left()` already tells a call that is left to nothing, or given a name that its function never reads. It would be asked by `.violations()` and by a preset that was given
  `report="return"`, and would pass over a statement in a `with` or a `try`.
- It says what to write: `.check()`, the rule in `RULES`, or the preset without `report`.
- The two statements in `packages/py/tests/test_terminals.py` that are outside a `with` get a name that is read.

The other way is a line beside the summary of `eess check` for findings that were made and handed back. It would serve both languages, but it fails nothing, it cannot know whether the
author read them, and it says nothing in a test function, where a preset with `report="return"` passes just as silently. TypeScript has no reading of the author's text, so there that
line is what is left; it is decided apart from this.

## Verification

- [ ] The rule file above is refused by `eess check`, and the same two statements in a test function fail the test.
- [ ] `with pytest.raises(ArchConfigError): rule.violations()` stays as it is, and so does a value that is read.
