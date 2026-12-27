# Bug 0777: a rule that examines nothing suggests what its message says

## Status

- **State:** Draft
- **Severity:** Low. Wording: the `suggestion` of the finding repeats its `message` word for word, so the line
  that should say what to do says nothing new.
- **Origin:** review · the product review of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  tasks 75 and 81 (its record R6), reproduced with the generated builder
- **Reported:** 2026-12-18
- **Scope:** rooted in the kernel (the kernel's suggestion for a rule that examines nothing), so it is to be fixed there, for every host, not in eess-py alone: the audit of eess-py against the family (2026-12-18), recorded in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s section I.

## Symptom

A rule whose selection is empty (a dead glob, or a source that loaded no file) gives a finding whose `suggestion`
is its `message` again. The message also speaks of a `tsconfig` and of `.expectEmpty()`, TypeScript's words, in an
eess-py run.

## Reproduction

The reproduction of [bug 0776](./fixed/0776-eess-py-says-a-glob-matches-no-file-without-the-root-it-read-from.md); print
`said["findings"][0]["suggestion"]` beside the message: the two are the same text.

## Root cause

Not looked into: where the kernel writes the zero-loaded and dead-glob findings, the suggestion is set from the
same text.

## Fix

Not designed: the suggestion says what to do (correct the glob, or run from the project's folder). The Python
wording of the message is task 43's.

## Verification

- [ ] The suggestion of the reproduction's finding differs from its message and says what to do
