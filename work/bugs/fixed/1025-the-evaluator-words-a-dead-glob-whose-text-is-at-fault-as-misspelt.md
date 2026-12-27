# Bug 1025: the reference evaluator words a dead glob whose text is at fault as a misspelt path

## Status

- **State:** Fixed — 2026-12-26, on the branch `eess-py-conditions`, with task 94 of the plan: the evaluator reads the three text faults first, as the engine does.
- **Severity:** Low. The defect is the reference evaluator's (`native/conformance/record/py`), which no adopter runs, and it is in the words of one finding, never in a verdict: the glob is dead by both, and the rule fails by both. No recorded rule and no rule the random step draws writes such a glob (the random rules make their globs from the project's folders), so nothing is red today.
- **Origin:** self-found · building task 100 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), 2026-12-26
- **Reported:** 2026-12-26 · **Fixed:** 2026-12-26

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

## Fix

`diagnosed` (`native/conformance/record/py/rules.py`) asks `text_problem` first: a leading `/`, a `../` anywhere, a `./`
after the first, each with the engine's words and what to write, and a glob written whole under a root given whole before
them. The review of the pull request of task 94 found what this cost beyond the words: under `notExist` the evaluator passed
a rule over such a glob, which the engine fails as a broken selector, and no recorded rule held the shape.

## Verification

- [x] The recorded set `absence` holds a rule of absence over each of the three texts, and a rule that asserts something over a leading `/` (its dead-glob finding in the engine's words), recorded by the evaluator on CPython 3.12 to 3.15 and answered alike by the engine.
- [x] A sabotage row turns the text fault into none at fault, red by those rules.
