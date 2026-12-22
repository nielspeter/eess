# Bug 0866: a pattern the engine cannot read is refused without being named

## Status

- **State:** Draft
- **Severity:** Low — the refusal is right and fails the run; its words send the author looking.
- **Origin:** self-found · [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 80
- **Reported:** 2026-12-22

## Symptom

A rule with a pattern the engine's reader refuses, `(?P<x>Foo)`, over one class, asked of each engine:

| Engine       | What it says                                                                    |
| ------------ | ------------------------------------------------------------------------------- |
| eess-mermaid | `pattern /(?P<x>Foo)/ is not read by the native engine: Invalid group modifier` |
| eess-ts      | `Invalid group modifier`, for a selector and for `excluding()`                  |
| eess-md      | `` `haveTitle()` with a name that is neither text nor a pattern ``, which it is |

eess-ts names no pattern and no step, in a rule that may hold several. eess-md names the step and gives a reason that is
false.

A JavaScript author meets it only where V8 reads a pattern and the engine does not; an author in a language that does not
check ECMAScript patterns itself meets it at the first slip.

## Root cause

eess-ts's `regex_of` (`native/crates/eess-ts-native/src/fn_eval.rs`) returns the regular expression reader's own error
as the rule's reason. eess-md's `name_of` (`native/crates/eess-md-native/src/judge.rs`) answers `None` for a pattern it
could not compile as for a value that is no pattern. eess-mermaid's words are its own.

## Fix

Not built. The kernel words it once, as eess-mermaid does, with the step's name before it, and the three read it there.
Shared with [bug 0865](./0865-an-engine-ignores-a-patterns-flag-it-does-not-know.md): both are `JsRegex::new`'s answer.

## Verification

- [ ] `a_pattern_no_engine_can_read_is_refused_and_never_read_as_another_languages`
      (`native/crates/eess-seam/tests/seam/plan_values.rs`) asserts that each engine's reason holds the pattern.
