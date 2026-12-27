# Bug 1050: `eess check` refuses a rule file that holds only a call that judged

## Status

- **State:** Draft
- **Severity:** Medium (raised from Low by the adopter's review of pull request 460). It fails closed: every route is red when it should be, never a false pass. But the one thing a Markdown-and-Gherkin adopter asks first of two dialects, that the stories cite real scenarios, cannot be run alone through the family's one command, and each way round it costs something (Symptom, the five measured).
- **Origin:** self-found · building task 91 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), running the examples of `docs/python.md`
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

The adopter's review of pull request 460 measured what this costs a reader of `docs/python.md`, each by a run:

1. That the stories cite real scenarios is the first wish of an adopter with Markdown and feature files, and it is the one
   check that cannot be run alone through `eess check`.
2. The way round it that borrows another file's rules (`from spec_rules import RULES, specs` in a second file) has that
   rule judged twice when every rule file is passed, as anyone passes them: `5 rules across 4 files` for four rules, and
   its findings twice when it fails.
3. Where the call finds something, the file's own rules are not judged in that run, so one broken citation hides every
   other finding of that file until it is mended.
4. In a green run the call leaves no trace: `✓ eess — 1 rule across 1 file · 0 failing` counts the rule beside it and
   nothing of what the call examined. A call that examined nothing is red (`emitter/pass-without-evidence`), so this is no
   false pass, but the denominator a reader is told to read says nothing of the call.
5. The two messages point at each other. The `Fix:` of a rule file that stopped at a call ends "A preset is judged where
   it is called, so call it in a test of its own, or in another rule file"; a rule file of its own is what this bug
   refuses, with "defines no RULES: hold its rules in a module-level list", which a call cannot do.

`docs/python.md` puts the call in the rule file whose rules it belongs with, above `RULES`, and says what a stopped file
means for that file's rules (3 and 4 stand; 2 is avoided).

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
- [ ] The `Fix:` of a rule file that stopped at a call names no route that `eess check` refuses.
- [ ] A green run's summary says what a call that judged as the file was loaded examined.
