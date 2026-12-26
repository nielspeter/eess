# Bug 1025: the reference evaluator words a dead glob whose text is at fault as a misspelt path

## Status

- **State:** Draft. Measured, not fixed: the evaluator's file was another branch's while this was found.
- **Severity:** Low. The defect is the reference evaluator's (`native/conformance/record/py`), which no adopter runs, and it is in the words of one finding, never in a verdict: the glob is dead by both, and the rule fails by both. No recorded rule and no rule the random step draws writes such a glob (the random rules make their globs from the project's folders), so nothing is red today.
- **Origin:** self-found · building task 100 of [plan 0686](../plans/0686-eess-py-the-python-dialect-on-the-native-engine.md), 2026-12-26
- **Reported:** 2026-12-26

## Symptom

Since task 100 the engine says first what a dead glob's text alone settles, by the kernel's
`glob_syntax::repo_relative_text_problem`, as eess-md says it of a corpus's glob. The evaluator's
`diagnose` (`native/conformance/record/py/rules.py`) does not read the text, and says what the engine
said before:

| the glob     | the engine                                                                                                            | the evaluator                                                                                       |
| ------------ | --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `/src/**`    | a leading `/` can never match a path relative to the project's root: write 'src/\*\*'                                 | no file under the project's root has such a path: a segment is misspelt, or names what is not there |
| `../x/**`    | a `../` segment can never match a path under the project's root: name a folder under it, or change the project's root | the same                                                                                            |
| `src/./a.py` | a `./` segment after the first can never match a path: write 'src/a.py'                                               | the same                                                                                            |

Measured by calling `rules.diagnose(glob, root, {"root": "."}, ["src/a.py"], [], {"ignored": [], "others": []})`
under CPython 3.12, and the engine's by `a_dead_glob_whose_text_is_at_fault_says_what_to_write`
(`native/crates/eess-py-native/tests/rests.rs`).

## What it costs

A recorded rule with such a glob, or a random rule once the random rules write one, would be red on the
words of its dead-glob finding with the engine right.

## Fix (not designed)

`diagnose` asks the three text faults first, as `repo_relative_fault` does
(`native/crates/eess-kernel-native/src/glob_syntax.rs`), a glob written from the working directory under
a root given whole before them, and a recorded rule holds each.
