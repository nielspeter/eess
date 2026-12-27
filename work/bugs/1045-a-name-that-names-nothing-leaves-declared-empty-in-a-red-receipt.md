# Bug 1045: a name that names nothing leaves `declaredEmpty` in a red receipt

## Status

- **State:** Draft
- **Severity:** Low. No door reads it as a pass (measured by the review: `check()` and `warn()` raise, `eess check` exits 1 in `json` and `terminal`): the receipt holds a finding and evidence that contradicts it.
- **Origin:** review · the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its should-fix 8
- **Reported:** 2026-12-26

## Symptom

`calls(p).that().call("os.sytem").should().not_exist()`: one finding, "this rule's target call("os.sytem") names nothing",
`examined: 0`, `declaredEmpty: true`. A glob at fault under the same rule gives the kernel's finding of a broken selector and
no `declaredEmpty`. A source that loaded nothing gives `sourceEmpty: true, declaredEmpty: true` too, as the family's
`host_rule` writes it.

## Root cause

The kernel's terminal clears the declaration where a dialect says a selector is at fault (`WhyNothing::Broken`), and says its
own finding of that. A name's fault is eess-py's own finding (`PyRule::faults`, by each run of pytest), made apart from the
terminal: to clear the declaration through the same door would say the fault twice, and to clear it otherwise is a second
door into the kernel's evidence. Not the same few lines, so it is left.

## Fix

Not built. Either the name's fault of a filter becomes the selector's (one finding, the kernel's words, the evaluator and two
recorded rules with it), or the terminal takes "a finding of the rule itself was made" from the dialect and declares nothing
over it. The empty source is the family's to decide with it.

## Verification

- [ ] A receipt with a finding about the rule itself never says `declaredEmpty`, held by a recorded rule of eess-py and a test of the kernel's terminal.
