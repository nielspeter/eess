# Bug 1108: a run of eess-md took 54 seconds in an adopter's tree, and nothing here reproduces it

## Status

- **State:** Draft. An observation, not reproduced: the figures are the adopter's, and no tree made here costs a fiftieth of them. It stays Draft until the adopter's measurement names a cause, and is then a bug with that cause, evidence for [bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md), or rejected.
- **Severity:** Medium, if it is as reported: a cost, never a verdict. Two rules over 91 documents took 54 s, where eess-py reads the same project's Python in 4 s (its figures) and this repository's own gate judges some 590 documents in about 10 s.
- **Origin:** inbound · a second Python adopter's run of eess-md 1.0.6 (`eess` 1.0.6, `eess-binding` 1.1.0, from PyPI, Python 3.12, Linux x64) over its Markdown documents, 2026-12-28
- **Reported:** 2026-12-28

## Symptom

As reported, and not seen here. Two rules, `links(c).that().are_internal().should().resolve()` and
`pointers(c).should().resolve()`, over 91 Markdown documents, 13 findings:

- 54 s with the corpus's roots limited to six globs of the project's own folders;
- 75 s with `roots=["**/*.md"]` and an `ignore` for three folders.

The project has a Python backend with its environment in the tree and a Next.js site with a large `node_modules`.

## Reproduction

None. What was tried, on the released packages in Python and in Node, on generated trees of about 260,000 files
([bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md) has the commands and the
table):

| tried                                                                    | cost                                  |
| ------------------------------------------------------------------------ | ------------------------------------- |
| 200,000 files under `node_modules`                                       | 0.5 s: not entered                    |
| the same 200,000 under a folder of another name                          | 1.0 to 1.5 s, 107 MB                  |
| the same, with an `ignore` for that folder                               | 1.4 s: `ignore` is after the walk     |
| 30,000 files under `.venv`, 30,000 under `.next`                         | within the noise of 0.5 s             |
| one rule, two rules, three rules in the rule file                        | the same: one walk for a rule file    |
| a pointer written as a bare file name; a broken link; a link to a folder | within the noise                      |
| a git repository around the tree                                         | within the noise                      |
| 2 GB in four files in a walked folder                                    | 0.5 s: no content is read by the walk |

So the one cost found is the walk of folders outside seven names, at about five microseconds a file. At that rate
54 s is some ten million files, which no such project has.

## Root cause

Not known. What is left untried, each a guess and no more: a tree whose walked folders hold far more files than was
supposed; folders that are slow to list (a network or a container's file system, a cold disk); documents or link
targets that are very large; something in what the links and pointers of the real documents name.

## What the adopter has been asked to measure

In a copy of its tree, not its working one:

1. Count the files outside the seven names the walk leaves out (`node_modules`, `.git`, `dist`, `coverage`, `.output`,
   `.nuxt`, `.vercel`), links not followed, by top folder.
2. Time the rule file as it is, twice (`/usr/bin/time -v`), for the wall time, the user and system time and the peak
   memory: a walk shows as system time and a large peak.
3. Move the largest such folder away and time it again.
4. Time each rule alone, and the rule file with a corpus of one document.

## Fix

None until a cause is named.

## Verification

- [ ] The adopter's four measurements are written here.
- [ ] The cause is named and this record is disposed by it: a bug of its own with a reproduction on an invented tree, evidence added to [bug 1107](./1107-a-corpus-walks-every-folder-but-seven-whatever-its-roots-and-ignore-say.md), or rejected with the reason.

Deferred: none
