# Bug 1211: the wide comparison of the facts is run by nothing, and its recorded counts are old

## Status

- **State:** Draft. Measured on 2026-12-30. Nothing is built.
- **Severity:** Low. No verdict is wrong. A fact that comes to differ from CPython's in the six projects is seen only by who runs the comparison by hand.
- **Origin:** self-found · the review of [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md)'s first phase, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`wide.py compare` holds eess-py's facts against CPython's over six projects, and ends with exit 1 where a fact differs, or a count from
`native/conformance/record/py/wide-expected.json`. Run by hand on 2026-12-30 it gave:

| Python | Facts counted | Recorded  | Lookups in removed code | Recorded |
| ------ | ------------- | --------- | ----------------------- | -------- |
| 3.12   | 1,522,584     | 1,509,235 | 1,571                   | 1,524    |
| 3.15   | 1,528,063     | 1,514,706 | 1,682                   | 1,635    |

and one file that differs, which is [bug 1210](./1210-eess-py-does-not-see-an-import-of-a-name-with-a-combining-mark.md).

## Root cause

`.github/workflows/py-wide.yml` runs each Monday and calls `wide_rules.py compare`, the comparison of the rules. Of `wide.py` it calls `clone` alone. The
facts' counts are of 2026-12-17 (`ea5d552c2`). Later commits to the file moved the other counts, and the facts have been added to since.

Which of the later changes moved the counts is not looked into. An argument is no entry of its own there, so [plan 1069](../plans/completed/1069-eess-py-a-calls-arguments-are-facts-an-author-can-read.md) moved none of them.

## Fix

Not built. Either the weekly job runs `wide.py compare` too, or `wide.py` says that it is run by hand, and when. The comparison takes 6 to 9 minutes for each
Python on a busy desktop, 500 files at a time; in one piece it held 6.9 GB.

## Verification

- [ ] The counts are recorded again by a run that differs in no fact.
- [ ] A fact made to differ is seen by what the fix decides on.

Deferred: none
