# Bug 1054: a folder that cannot be listed inside a folder left out is passed over

## Status

- **State:** Draft. Read by a review, not run, not designed.
- **Severity:** Low, to be measured: a dead glob that would match Python in a folder that cannot be listed, inside a folder the walk leaves out, is read as matching none there, so a rule of absence about it may be green. Older than task 107: the walk passed such a folder over before it was bounded too.
- **Origin:** review · the enforcement review of the second pull request of task 107 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its second small finding, 2026-12-27
- **Reported:** 2026-12-27

## Symptom

`project::python_files_under` walks a folder left out to say what a dead glob matches there. A folder inside it that
cannot be listed is in the walk's `not_walked` and nowhere else: its files are not in the list, the walk did not give up,
and nothing says that part of the folder was not read.

## Fix (not designed)

A folder that cannot be listed there is the uncertain side, as a walk that gave up is: the glob is at fault where it may
match under that folder (`globs::may_match_under`), and says which folder could not be read.

## Verification

- [ ] When fixed: a rule of absence whose glob may match under a folder that cannot be listed, inside a folder left out, is red and names it; run as a user that cannot read the folder.
