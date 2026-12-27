# Bug 1017: The engines of eess-md, eess-gherkin and eess-mermaid do not say what they send a function

## Status

- **State:** Draft
- **Severity:** Low. A field the description says and the engine does not send raises where a record is read (`element-not-read`), and the rule is not judged; a field the engine sends and the description lacks is seen by the test alone, over the documents the test writes.
- **Origin:** self-found · building task 83 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-25

## Symptom

`check:api` holds eess-py's description of its elements to a table the engine writes (`steps.json`, `elements`). For the three
dialects whose description is read from TypeScript's interfaces it accepts a named Python test in place of a table (`HELD_BY`,
`scripts/check-api.mjs`): the test asks the engine for elements and compares their members with the description's fields. The
test asks the engine about every record: of eess-md's 21, 19 are sent and compared, and two are sent to no host
(`ParsedCodeBlock` and its verdict: the engine refuses a function over parsed code blocks, which a second test holds). This is
a named test that pytest runs in CI, not a comparison `check:api` makes. The gate holds only that the test is there, that its body
still has the line that compares, that it leaves out as sent to no host what `HELD_BY` says and no more, and that its file names
every record: each is `api/element-differs`, and what the test asserts is pytest's to say. The gate reads words, so a test that is skipped,
marked as expected to fail, or returns before its comparing line is green to it (the second review of the pull request, S1): until
the engines have tables, this is a named test that review holds. A step of CI that runs the three tests by their ids and fails
unless each is reported `passed` would hold it; it is not built here, the workflows being another branch's.

## Root cause

eess-py's engine has one table of its records (`src/elements.rs`), which its test holds to a real `def`. The other engines make
each element's view where a rule or a query needs it, as JSON, in the form their recorded cases prove against TypeScript's. None
has a statement of the whole.

## Fix

Not built. Each engine writes its views' fields into its `steps.json`, held by a crate test to the views it makes of a fixture that has every kind, and `SENT_BY` names the file; `HELD_BY` goes.

## Verification

- [ ] `check:api` compares the three descriptions with their engines' own tables, and a field added to a view without its description is red there.
