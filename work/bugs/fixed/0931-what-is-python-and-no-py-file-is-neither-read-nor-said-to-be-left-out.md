# Bug 0931: what is Python and no `.py` file is neither read nor said to be left out

## Status

- **State:** Fixed — 2026-12-30, on the branch `what-eess-py-does-not-read-is-said`: a notebook, a Cython source, a `.pyw` file and a script with no suffix are named beside the verdict of every `eess check`, and a rule of absence that matches nothing else is no pass. None of them is judged: [bug 1220](../1220-eess-py-judges-no-script-whose-name-has-no-suffix.md) is what that leaves.
- **Severity:** Medium — a rule is green over code it did not read, and the run's note of what was left out does not name it.
- **Origin:** self-found · the adopter's review of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-30
- **Scope:** eess-py, the walk (`project.rs`), what a file is (`unread.rs`), its note (`judge/rests.rs`) and why a glob is dead (`globs.rs`).

## Symptom

`app/` with `a.py`, `fast.pyx`, `gui.pyw`, a notebook, and a script `run` whose first line is `#!/usr/bin/env python3`; each but `a.py`
imports `socket`. Measured on 2026-12-23, and again on 2026-12-30 with the released eess-py 1.1.2:
`modules(p).should().not_import(modules_named("socket"))` passes, `left_out` is empty, and the
run says "read 1 Python file under `…`". Python runs each of them (`.pyx` once compiled). No page of eess-py's says that only `.py` is
read.

The plainest form is a rule about the scripts themselves. `calls(p).that().reside_in("ru*").and_().call("os.system").should().not_exist()`
passed over a folder of scripts that call it: the glob "matches no Python file, only others", which a rule of absence takes for "it is not there".

## Root cause

The walk keeps `.py` files, and counts only those in what it leaves out.

## What was counted

Over the 314 real projects that eess-py is measured on. The local copies hold their `.py` files alone, so the file lists were read again
from where each came: of 185 applications the tree of the pinned commit, of 129 libraries the source archive with the pinned hash.

| what                                                        | projects | files |
| ----------------------------------------------------------- | -------: | ----: |
| a notebook (`.ipynb`)                                       |       46 |   171 |
| a Cython source (`.pyx`)                                    |       15 |   161 |
| a `.pyw` file                                               |        0 |     0 |
| a script with no suffix, and a first line that names Python |       24 |   185 |
| **any of them**                                             |   **79** |   517 |
| a stub (`.pyi`)                                             |       27 | 1,169 |

Of a file with no suffix the first line must be read. An application has 3 such files in the median and 917 at most. Opening 50,000 of them and
reading the first line took 0.25 s from a warm disk cache, about 5 µs each.

**What judging the scripts would do** was tried with the released package: each of the 185 scripts was given the suffix `.py`, and six rules over
the whole project were run with and without them. Four scripts, in three projects, do not parse (Python 2, or a syntax this Python refuses), so
every rule would be red there. The rest add 1,077 lines that say "not known", more than violations (831), of which 528 are `print()` in a
script, where it is right. (No package was installed, so in a project's own environment fewer would be "not known".)

## Fix

**They are said, and none is judged.** Nothing imports such a file by the path importlib searches, so it is no module of the project; a notebook
and a `.pyx` file are no text Python compiles; a `.pyw` file is met nowhere in the corpus; and a script would turn projects red that did nothing
([bug 1220](../1220-eess-py-judges-no-script-whose-name-has-no-suffix.md)). The tools of the same kind read a script with no suffix only where
the caller names it.

- The run's first note goes on: "; not read, for eess-py reads only `.py` files: 2 notebooks (`docs/a.ipynb`, `docs/b.ipynb`), 1 script whose
  first line names Python (`bin/run`)". Each kind has its count and its first three files, and a project with none has the line it had. 235 of the 314 have none.
- `left_out` holds each such file with why, as it holds a folder.
- **A glob that matches such files and no `.py` file is at fault**, as one that matches what the walk leaves out is: a rule of absence
  about them is red, and says which file is there and that a rule about `.py` files alone has a glob that ends in `.py`. That clears a rule of
  absence and no other, so another rule is told only which file its glob matches.
- **A file with no suffix that cannot be read is named with them**, and is there for a rule of absence as they are: that it holds no Python is not
  known (found by the review: after `chmod 000 bin/run` the rule about `bin/r*` was green, and nothing named the file). It reds no other rule, as an unreadable `.py` file does, for it may
  as well be a text.
- The project's `ignore` leaves them out as it does `.py` files, and counts them. A glob of `ignore` that matched only such files was refused as
  one that "leaves nothing out"; it is taken now.
- A project of nothing else says so beside "No Python file lies under the project's root".

**A stub is not said.** Python never runs a `.pyi` file: what it imports is for a type checker. Nor is a script whose name has another suffix, or whose
first line does not have the word `python` in it. That is a search in the line, and does not tell which program runs. `docs/python.md` says it ("Which files it reads").

**The walk's cost** is one open for each file with no suffix, once for a project that is held. Over a tree of 1,000 `.py` files and 20,000 with no
suffix a read of the project takes 1.13 s of processor time, where it took 0.93 s, and a rule on a read that is held 0.06 s, as before.

## Verification

- [x] Red first, on the released eess-py 1.1.2: the symptom's rule passes with an empty `left_out`, by `check()` and by `eess check`. On this branch: the note names each kind (`packages/py/tests/test_rests.py`, `test_a_green_says_what_is_python_and_was_not_read`), and nothing where there is none (`native/crates/eess-py-native/tests/rests.rs`, `a_green_says_what_was_read_and_in_which_environment`).
- [x] A rule of absence about such files is no pass, and what its finding says to do clears it: `native/crates/eess-py-native/tests/rests.rs`, `a_rule_about_python_that_is_not_read_is_no_pass`.
- [x] Recorded by the reference evaluator on CPython 3.12 to 3.15: the nine rules of `native/conformance/cases/py-rules/unread`, each with a verdict written by hand. No other recorded answer moves.
- [x] What cannot be read: `a_file_with_no_suffix_that_cannot_be_read_is_said` in `native/crates/eess-py-native/tests/rests.rs`, red on the engine before it. The superuser reads a file of any mode, so there the unit test in `unread.rs` alone holds it.
- [x] 20 sabotage rows, each red: `unread: …`, and beside their neighbours in `globs: …`, `rule: …`, `rests: …` and `door: …`.
