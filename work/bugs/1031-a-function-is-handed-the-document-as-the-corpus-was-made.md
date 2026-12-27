# Bug 1031: A function is handed the document as the corpus was made, and the call judges the file as it is

## Status

- **State:** Draft
- **Severity:** Low. A false pass only where a file of the corpus is changed between `corpus()` and the call in one process, in both languages; a rule file makes the corpus and calls at once. A file that is new by then fails the call, loudly.
- **Origin:** self-found · building task 120 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)
- **Reported:** 2026-12-26

## Symptom

```python
read = corpus(roots=["docs/**"])
# docs/user.md is rewritten: its heading now says "Entity: Job Schedule", and its diagram still draws `User`
table_er_agree(read, table=…, docs="docs/user.md", entity=from_heading, report="return")
# examined 1, no finding: `from_heading` was handed the text of before, and answered "User"
```

A corpus made after the change finds `erDiagram does not declare entity 'JobSchedule'`. TypeScript answers the same, measured
with the same files. A document that was added since is named by the engine and held by neither host's corpus: Python faults
(`element-not-read`), TypeScript throws "the engine named an element the arguments do not hold".

## Root cause

eess-crossvalidate's engine reads the corpus again as the function is called (`corpus_of`, `native/crates/eess-crossvalidate-native/src/call.rs`),
and names each document to the host by its path alone (`{"document": <path>}`). The host looks the path up in the corpus its
author made, which holds each document as it was read then (`packages/crossvalidate/src/native/glue.ts`, `elementOf`;
`_argument`, `packages/crossvalidate/python/src/eess_crossvalidate/_runtime.py`).

## Fix

Not built. The engine sends what it read of the document with the call, as eess-md's engine does for a rule's function, and both
hosts make the record of that; or the hosts read the corpus again where the call is made.

## Verification

- [ ] The call above finds the entity that the file names by then, from both languages.
