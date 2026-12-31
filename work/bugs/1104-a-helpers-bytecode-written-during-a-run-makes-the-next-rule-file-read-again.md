# Bug 1104: a helper's bytecode written during a run makes the next rule file read the project again

## Status

- **State:** Draft. Seen in a test of eess-py's own; not measured on a project of size.
- **Severity:** Low: a cost, never a verdict, and paid once for each change of a helper: one read of the project more in
  the run that imports a rule file's helper for the first time. The two seconds of
  [bug 1085](./fixed/1085-a-file-changed-just-before-the-run-makes-two-rules-cost-twice-in-time-and-memory.md) came with it
  until that was fixed.
- **Origin:** self-found, counting the reads of one run for
  [bug 1083](./fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md).
- **Reported:** 2026-12-28

## Symptom

Three rule files of one project in one `eess check`, on files at rest; the third imports its `p` from a helper module
that lies beside it in the project (`from shared_project import p`). Counted where the engine reads a project
(`eess_binding._native.python_projects_read`, on a wheel of `fix-eess-py-read-once-a-run`): two reads. With
`sys.dont_write_bytecode` set: one.

## Reproduction

`test_one_eess_check_judges_the_rule_files_of_one_project_on_one_handle` in `packages/py/tests/test_held_reads.py`, with
its line that sets `sys.dont_write_bytecode` taken out: "the project read once for its three rule files" fails with 2.

## Root cause

Python writes the helper's bytecode as it imports it, into a `__pycache__` it makes beside the helper, which is in the
project's folder. The walk leaves `__pycache__` out, but the folder that now holds it is one the read listed, and its
stamp has moved: the read that was made before the import no longer holds, and the next rule is judged on a new one. That
is the rule working: the project's folder did change. And the new read is made within two seconds of that change, so
until [plan 1102](../plans/completed/1102-a-young-stamp-is-settled-by-what-the-path-holds.md) was built the rules after it
read again too
([spike 1074](../spikes/1074-why-a-run-right-after-a-change-reads-the-project-for-every-rule.md)).

It is paid where the bytecode is written: the first run after the helper is made or changed. The rule file itself is
compiled from its source each time and writes none.

## Fix

Not designed. Three ways to be weighed: `eess check` imports a rule file's helpers without writing their bytecode, as it
already compiles the rule file itself from its source; or the read's listing of a folder leaves out what the walk leaves
out, so that a `__pycache__` made beside the project's files is no change to it; or nothing, and the pages say so, as
they already tell a script that edits and runs again within a second to set `PYTHONDONTWRITEBYTECODE=1`
(`docs/python.md`, "Where the rules run").
[Plan 1102](../plans/completed/1102-a-young-stamp-is-settled-by-what-the-path-holds.md) took the two seconds away and not
the read.

## Verification

- [ ] Measured on the reproduction of [bug 1083](./fixed/1083-each-rule-files-project-reads-the-project-again-in-one-eess-check.md): `third.py fourth.py` with the helper's bytecode removed first, against the run after it.
- [ ] The test named above passes without setting `sys.dont_write_bytecode`.
