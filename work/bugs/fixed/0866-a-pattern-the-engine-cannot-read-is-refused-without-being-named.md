# Bug 0866: a pattern the engine cannot read is refused without being named

## Status

- **State:** Fixed — 2026-12-22, on the branch `eess-py-patterns`: every dialect names the pattern and the step it was given to, in the kernel's words.
- **Severity:** Low — the refusal is right and fails the run; its words send the author looking.
- **Origin:** self-found · [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 80
- **Reported:** 2026-12-22 · **Fixed:** 2026-12-22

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

The kernel's `compiled` (above) names the pattern in its refusal, and `why_refused` beside it names the step: where a
dialect refuses a plan, it is asked whether the plan holds a pattern that is refused, and says that one with the innermost
step or call it was given to: `haveNameMatching(): pattern /(?P<x>Foo)/ is not read by the native engine: Invalid group
modifier`. It is asked only of a plan that is refused already, so no rule is refused that was judged. eess-ts, eess-md,
eess-mermaid, eess-gherkin, eess-crossvalidate and eess-py ask it where each turns a refusal into its answer; the 61
places in eess-ts that read a pattern say nothing of their own.

## Verification

- [x] The same test asserts each engine's reason whole, the step, the pattern and its flags, for eess-ts, eess-mermaid and
      eess-md; eess-py's is `the_terminals_are_the_kernels_with_the_rules_exclusions` in
      `native/crates/eess-py-native/src/judge.rs`.
