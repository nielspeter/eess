# Bug 1050: `eess check` refuses a rule file that holds only a call that judged

## Status

- **State:** Draft
- **Severity:** Low. It fails closed: the run is red, never a false pass. What it costs is a way to run eess-crossvalidate, or a preset of eess-md's, alone through the family's own command, and a message that tells the author to write what the file cannot have.
- **Origin:** self-found · building task 91 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), running the examples of `docs/python.md`
- **Reported:** 2026-12-26

## Symptom

A rule file in Python whose only check is a call that judges where it is called:

```python
# story_rules.py
from eess_crossvalidate import scenario_citations_resolve
from eess_gherkin import features
from eess_md import corpus

scenario_citations_resolve(corpus(roots=["docs/**/*.md"]), features(roots=["specs/**/*.feature"]))
```

Where the call finds something, `eess check story_rules.py` reports it and exits 1. Where it finds nothing, having examined
the corpus, the run is red all the same (measured at 008c5eeb, from the installed wheels):

```
  Rule: eess: rule file

  RULES is refused in this rule file, so it enforced nothing in this run: Rule file "story_rules.py" defines no RULES: hold its rules in a module-level list, `RULES = [rule1, rule2]`, as eess check and pytest read them.
```

With `RULES = []` it says "RULES holds no rule, so it enforces nothing". Both sentences are false of this file: the call
enforced something, and it makes no rule that a list could hold. An author whose first check is that the stories cite real
scenarios cannot run it through `eess check` at all, and is told to do what cannot be done.

## Root cause

`eess check` knows a rule file by its `RULES` alone (`packages/core/python/src/eess/_cli.py`, `_loaded`; `rules_of` in
`packages/core/python/src/eess/_runtime.py`). A call that judged as the file was loaded leaves nothing the command reads:
its receipt goes back to the author's line and is dropped there. eess-ts's command refuses a file that contributes no
rules in the same way, so this is the family's rule, met by a door that only Python's authors are sent through:
eess-crossvalidate in Python has no rules, and `docs/python.md` has to tell its reader to put the call above another
file's rules, or to run it as a test.

## Fix

Not built, and a decision first. Either the command counts a call that judged as the file was loaded (its receipt, with
what it examined, as a rule's is counted), so that a file of such calls is a rule file; or the two sentences say what to do
with such a file (call it in a test, or beside rules). A call that examined nothing must stay red either way
([ADR-010](../../adr/010-a-pass-is-constructed-from-evidence.md)).

## Verification

- [ ] A rule file that holds only a call of eess-crossvalidate's that judged and found nothing is green in `eess check`, with what it examined counted, or is refused in words that say where such a call goes.
- [ ] The same file whose call examined nothing is red.
