# Bug 1032: A text with a lone surrogate, answered by a function, is refused under another name

## Status

- **State:** Draft
- **Severity:** Low. Loud, never a pass: the rule or the call is refused. The name is wrong (`rule-kind-not-ported`) and the function is not said.
- **Origin:** review · the enforcement review of pull request 456 (task 120 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its small 1
- **Reported:** 2026-12-26

## Symptom

```python
table_er_agree(read, table=…, entity=lambda doc: "Job\ud800")
# Refused (rule-kind-not-ported): the host's answer is not JSON: unexpected end of hex escape
```

The same for a citation's `path`, and for any plain function of any dialect (`apply`). Measured by the reviewer; older than
that pull request.

## Root cause

`eess._functions.Answering` writes its answer with `json.dumps`, which writes a lone surrogate as `\ud800`; the engine's reader
refuses that text, and the host reads the refusal as a rule the engine does not judge.

## Fix

Not built. The dispatcher refuses an answer that holds a text which is no Unicode text, by name
(`author-function-answered-no-data`), with the function and the one it was asked about, before it is sent.

## Verification

- [ ] The call above raises `ArchConfigError` naming `entity`, the document and the text.
