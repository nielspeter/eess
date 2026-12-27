# Bug 0965: an eess-py rule follows the process to another folder

## Status

- **State:** Fixed — 2026-12-23, on the branch `eess-py-project-folder`, for task 82 of [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md).
- **Severity:** High. A fake green: a rule passed on a tree its author did not name, and said how many modules it had examined there. No caller could prevent it beside another thread.
- **Origin:** self-found · the second review of forks and threads, of pull request #432, its S1. Older than what that review read.
- **Reported:** 2026-12-23 · **Fixed:** 2026-12-23

## Symptom

```python
os.chdir("one")                                    # app/api.py imports sqlite3
rule = modules(project()).that().reside_in("app/**").should().not_import(modules_named("sqlite3"))
rule.check()                                       # fails, as it should
os.chdir("../two")                                 # another project, whose app/api.py does not
rule.check()                                       # passes, with examined=1
```

It passes as well where `two` is the first folder it is judged in. The folder is the process's, so another thread's `os.chdir()` does the same: with a second thread that stands in
the other folder by turns, 145 of 300 judgements of a rule that fails passed. The same rule of eess-md, over a `corpus()`, failed 300 of 300 times.

## Reproduction

`test_a_rule_is_judged_in_the_folder_its_project_was_written_in` in `packages/py/tests/test_terminals.py`: four ways to write a root, and the folder changed by this thread or by another
one that has ended, so it fails each time and not by chance. All eight were red, through `.check()` and `.violations()`.

## Root cause

`Project` held its root as it was written, and read it from `os.getcwd()` as each rule was judged (`packages/py/src/eess_py/_runtime.py`: the folder, the roots' paths and the request's
`cwd`). In the family a project or a corpus is of the folder it was made in: eess-ts resolves its tsconfig's path as `project()` is called (`packages/ts/src/core/project.ts`), and
eess-md's `corpus()` reads there.

## Fix

A `Project` keeps the folder the process stood in as it was made, and everything about it is read from there: its folder, the paths of its roots and runs, the question whether what they
were derived from still holds, and the request. A root that is a link is kept as written and followed as each rule is judged, as before.

A report shows each path from where the process stands by then (`reportFrom` in the request, `report_from()` in `native/crates/eess-py-native/src/judge.rs`): `../one/app/api.py`, as a rule
of eess-md's and of eess-ts's does. From the kept folder it was `app/api.py`, which in `two` names another file. A project made where the working folder is gone is refused by name.

This turns round what the enforcement review of #399 asked for as its P3 ([bug 0832](./0832-a-first-host-read-misses-a-change-made-just-after-the-host-began.md)): that a held project
answer for the folder the process had moved to. What that was after, that a held read is never stale, holds as before: a change under the kept folder is read again.

## Verification

- [x] Red first: the eight cases above, and the three below.
- [x] In place of P3's test, `test_a_held_project_answers_for_its_own_folder_and_a_new_one_for_the_folder_it_is_made_in` (`packages/py/tests/test_held_reads.py`): the held one still answers for
      `one`, and a new `project()` made after the change of folder answers for `two`.
- [x] `test_a_change_under_a_projects_folder_is_read_again_from_another_one`: a change to what the roots are derived from, and to a file the rule judges, each made while the process stands elsewhere.
- [x] The review's own script of two threads, with this fix: the rule fails 300 of 300 times, as eess-md's does.

Deferred: none.
