# Bug 0969: a name taken from a module nobody finds is said to be none of those asked for

## Status

- **State:** Fixed — 2026-12-23, on `eess-py-bug-0969`.
- **Severity:** High: a false green. `have_decorator` leaves such a function out and tells nothing, so `.expect_empty()` passes over it; `not_call` and
  `not_read` pass over such a name too. The engine knows that it cannot see the module, and the import rules say so of the same import.
- **Origin:** self-found · the review of [bug 0960](./0960-what-only-an-outer-run-selects-is-not-counted.md) found it with `have_decorator`
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

A workspace of two members. `marks_x` lies in the tests of `apps/a`, and a test of `apps/b` imports it, which pytest run from `apps/b` does not find:

```python
# apps/a/tests/marks_x.py
from functools import cache as mark

# apps/b/tests/test_b.py
from marks_x import mark


@mark
def of_b(x: int) -> None: ...
```

Over `project(".", runs="members")`:

| the rule                                                                           | said                                                                                                    |
| ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| `functions(…).that().have_decorator("functools.cache")` … `.expect_empty()`        | **green**, none examined, no cause                                                                      |
| `modules(…).that().reside_in("apps/b/**").should().not_import(files("apps/a/**"))` | red: "what `from marks_x import mark` imports is not known: only another run of pytest finds `marks_x`" |

With `runs="together"`, where `marks_x` is found, the first rule is red, one examined.

It takes no workspace. With one file, and a module that nothing holds:

```python
from nowhere_x import cache, mark


@mark
def other(x: int) -> None: ...


@cache
def same(x: int) -> None: ...


mark(len)
cache(len)
```

| the rule                                                | said                            |
| ------------------------------------------------------- | ------------------------------- |
| `functions(…).that().have_decorator("functools.cache")` | selects none, no cause          |
| `calls(…).should().not_call("functools.cache")`         | **green**, four calls examined  |
| `references(…).should().not_read("functools.cache")`    | **green**, eight reads examined |

## Root cause

Two answers of `Meant::in_a_gap` (`native/crates/eess-py-native/src/names/meant.rs`), and the reference evaluator gives both alike, so no comparison is red:

- A name that is taken from a module nobody finds is a cause only where its last part is the one asked for. `mark` is not `cache`, so it is none, whatever `marks_x`
  gives by that name.
- Where the last part is the one asked for, the module's own name may settle it (`Modules::settles`): `nowhere_x` cannot be `functools`. That is right of what an
  import imports. A module also hands on what it imports, and then `nowhere_x.cache` may be `functools.cache`.

## Decided

**A module of the project's own that is not found is a cause at each use of a name taken from it, whatever the name.** A third party's that is not installed stays silent, and
[the guide](../../../docs/python.md) says so as a limit. (Decided by the lead on a count and a design, 2026-12-23.)

Why not every module: to install one does not change the answer. Two modules with the one text `from functools import cache as mark`, one on the interpreter's path and one nowhere: the three
rules say nothing of either. eess-py does not follow what a library hands on, and a recorded verdict says that of both (`native/conformance/cases/py-rules/calls/rules.json`, "imported from what is not
there": "what it hands on is a limit, as an installed one's is"). A cause would send the author to install a package, and the rule would then pass as it did.

A module is the project's own where

1. another run of pytest finds it, as `marks_x` in the example;
2. a file of the project would be it, once that file's folder is given as one modules are imported from: the cause says which, `script_dirs=["tools"]`;
3. the nearest package or module over it that is found is the project's: `from ._ext import f`, where nothing is built.

What a module of the project imports is not the project's by that: `from app.compat import mark`, where `app/compat.py` takes `mark` from a library that is not installed, is silent.

One rule of `not_call` with twelve names, on Python 3.12, by the engine as it is now. "Imports" counts a module once for each file:

| over                                               | calls judged | causes before |  added | from imports | projects with any | added, had it been every module |
| -------------------------------------------------- | -----------: | ------------: | -----: | -----------: | ----------------: | ------------------------------: |
| the five projects of the wide job, installed       |      297,560 |            27 |    177 |           16 |            3 of 5 |                     about 1,600 |
| 285 installed packages, each as a project          |      657,032 |            93 |  7,496 |        1,023 |         30 of 285 |                    about 16,500 |
| 208 projects of the corpus, none of them installed |    4,332,279 |         2,847 | 71,313 |       13,972 |        128 of 208 |                   about 518,000 |

`not_read` with the same names adds 285 and 18,318 in the first two; `have_decorator("functools.cache")` adds 0, 141 and 2,914 in the three. No cause that was said before is lost, and none has other words.

- Of the 7,496, debugpy has 5,967 and onnxruntime 776: both put folders on the path at run time. `script_dirs` answers most: 174 of the 177 and 7,271 of them are of kind 2.
- The corpus is an upper bound: nothing is installed there, and a project under `src/` does not find itself. The other 106 of its 314 projects are not counted, for a `setup.py` may state
  their layout in code and eess-py refuses to derive their roots.
- Kind 1 is in none of the numbers: none of these projects has several runs.

## Fix

A name keeps, for each module it is taken of that nothing holds, what an import rule says of that module (`Gap::lacked`, `native/crates/eess-py-native/src/names/ways.rs`). `have_decorator`,
`call`, `not_call` and `not_read` ask it last (`Asked::of_the_lacked_too`, `src/names/meant.rs`), so every cause that was said before keeps its words. `why_its_own_is_lacked` (`src/imports.rs`) says whether
the module is the project's own, with the words and the remedy the import rule has. For kind 3 the remedy is another, for the package that would hold the module is the project's and nobody else's: "generate or install the module, or correct the name". Where a finder or a `.pth` line may serve the module, and a folder of the project would, the remedy names both.
Whose a missing module is was asked by the rule of cycles already; the two ask it in one place now (`Modules::held`, `Module::may_be_the_projects`).

**A `*` import in between.** `app/all.py` says `from .gone import *`, and another file `from app.all import mark`. The verdict written by hand for that case was red where the engine and the
reference evaluator both passed it: neither looked past the first module. Both follow a chain of them now.

The reference evaluator does it from the rule's sentence (`native/conformance/record/py/rules.py`, `Project.lacked`). Two recorded rules of `filters` have another answer, recorded again by it: a decorator taken from
`app.compat`, which their fixture lacks, is a cause.

## Tests

- `packages/py/tests/test_not_found.py`: the example with `runs="members"` and `runs="together"`; a folder that is no root, before and after `script_dirs`; `app.gone` and `.gone`; and a third party's, silent.
  Each through `have_decorator` and `call` with `.expect_empty()`, `not_call` and `not_read`. Red before: 16 of its 24.
- 22 rules in `native/conformance/cases/py-rules/calls`, over `fixture/lacked`, each with its verdict written by hand, on four Pythons.
- `a_name_that_another_run_has_the_module_of_is_not_known` (`src/judge.rs`): kind 1, which no recorded case can hold, for a case has one run.
- `test_what_only_the_outer_run_selects_in_a_nested_member_is_examined`, of [bug 0960](./0960-what-only-an-outer-run-selects-is-not-counted.md), has a cause more in three of its rules: the plugin's own run does not find `marks_x`. What
  it counts is as it was.
- 16 rows of the sabotage matrix, `lacked: …`, each red.
- The wide comparison (`native/conformance/record/py/wide_rules.py`) on 3.12 and 3.15: the engine and the evaluator agree on every rule, no count of findings moved, and the counts of causes are recorded again.

## Left

- [Bug 0977](../0977-a-name-imported-past-the-top-level-package-is-said-to-be-none-of-those-asked-for.md): a name imported past the top-level package.
- [Bug 0978](../0978-a-caught-class-of-a-module-nobody-finds-is-said-to-be-no-broad-one.md): a caught class.
- Nothing declares kind 3: an extension that is not built is a cause until it is. In the packages that is 225 of the 7,496, in at most nine packages (zmq's extension and chromadb's generated files among them).
- [Bug 0996](../0996-a-name-from-a-module-that-does-not-parse-passes-once-the-file-is-left-out.md): a module of the project's that is found and does not parse. This fix is of what is not found; once `ignore` leaves such a file out, every name taken from it passes.
- [Bug 0997](../0997-a-name-an-import-binds-is-certain-under-a-later-star-of-a-module-nobody-finds.md): a name an import binds, with a later `*` of a module of the project's that nobody finds.
- A `*` import of a module of the project's that is not there makes every name the file does not bind itself a cause, builtins among them: a settings file with `from .local_settings import *` under a `try` has one for each `bool()` and `int()`. Python's own answer turns on what that file binds.
  The way out is to generate it, or to leave the file out of the rule. [The guide](../../../docs/python.md) says so, and that a project under `src/` that is not installed has one for each name of its own package until `script_dirs=["src"]`.
- A name can be borne by chance: a project file `pydantic.py` makes a `pydantic` that is not installed look like the project's. To install it answers that. The cause offers the file's folder for `script_dirs` as well, and where the file binds no such name that answers nothing: the next cause says that `pydantic` is that file and binds no `BaseModel`. To ask the file first is not a change of words, so it is not made here. The wide job shows it: LangChain's core has 472 such reads
  on 3.15, where its environment holds neither `pydantic` nor `langsmith` and `langchain_core` has a file of each name, and one on 3.12, where both are installed: `transformers`, an optional library.
