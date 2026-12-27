# Bug 0940: a tool's start-up line makes every missing package "not known"

## Status

- **State:** Draft
- **Severity:** Low — no verdict passes for it. In the environment a project is developed in, 19 of 202 findings over fastapi name such a line. In one that lacks the project's packages there are far more (below).
- **Origin:** self-found · the coordinator's reading of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42 on public projects
- **Reported:** 2026-12-23
- **Scope:** eess-py, `resolve.rs` (`unless_served`) and [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3.

## Symptom

`coverage` installs `a1_coverage.pth`, whose one line starts coverage where `COVERAGE_PROCESS_START` is set. `pytest-cov` depends on it, so
nearly every environment that develops has it. The line serves no module. eess-py cannot tell that from the line, so an import that no
folder holds is not "not installed" but "not known": the line may serve it.

An import that is known to be missing cannot be `sqlite3`, so a rule against `sqlite3` passes over it. One that is not known may be, so it is
a finding. The same five common rules, on 2026-12-23, in an environment with eess-py alone and in one with `coverage` beside it, neither
with the project's packages:

| project     | findings without the line | with it | of which name the line |
| ----------- | ------------------------: | ------: | ---------------------: |
| attrs       |                        15 |      19 |                     10 |
| fastapi     |                       604 |     690 |                    613 |
| flask-admin |                        47 |     123 |                    112 |
| freqtrade   |                        53 |     298 |                    277 |

Over freqtrade the rule against `sqlite3` alone goes from 31 findings to 276.

The finding holds the line whole, 230 characters with its line breaks in it. What it says to do first is to install the package, since task
42, and that settles it beside the line.

`setuptools` is the second such case: `distutils-precedence.pth` puts `_distutils_hack.DistutilsMetaFinder` on `sys.meta_path`, which serves
`distutils` and nothing else of a project's.

## Root cause

[ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md) clause 3: while a finder of the environment's own, or a `.pth` line that runs code, is there, what no folder holds is declined by
name. It makes no exception, and an exception would be a claim about somebody else's code.

## Fix

Not built: a question for [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md). The two texts are known word for word, so eess-py could know them by their **exact text**, and take the
line for one that serves nothing. What to decide:

- whether a text known by heart is data from the interpreter (clause 1) or a guess that clause 3 forbids. The line runs a module of the
  package's, which the text does not show: `coverage.process_startup` may change under the same line;
- who notices when the next release writes another line: it is then declined again, which is noise and never a false green;
- for the finder, that its class name alone says nothing of its text.

What a verdict rests on names the file and says what to do since task 42, whichever way this goes. A finding could name the file too, in place
of its text: that changes the evaluator's words, and the sets that hold such a line are recorded again.

## Verification

- [ ] The question decided in [ADR-026](../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md).
- [ ] If the texts are known: red first, a package that is missing beside coverage's own line is said to be missing; and a line that differs in one character is still declined.
