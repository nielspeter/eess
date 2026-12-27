# Bug 0941: the section index test nears its time limit as the corpus grows

## Status

- **State:** Draft
- **Severity:** Low — a red run that says nothing of the code; no adopter meets it.
- **Origin:** self-found · the runs of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s task 42
- **Reported:** 2026-12-23
- **Scope:** `packages/md/tests/sections-corpus.test.ts`, "names, depths and lines equal doc.sections; each endLine is read from mdast positions".

## Symptom

`Test timed out in 5000ms`. The one case took 5.1, 5.7 and 5.0 s in three runs on a machine that others were using too, and 4.7 and 4.6 s on
043960b5, before the records of the work at hand. The limit is vitest's own, 5 s.

## Root cause

It reads this repository's own `work/`, `docs/` and `adr/`: 551 documents when it was written (2026-10-19), 899 and 8,246 sections now. The
first case to ask for `doc.root` has mdast's tree built for each document, and that is nearly all of its time. Measured apart on
2026-12-23, on the same machine:

| what                                                   |   time |
| ------------------------------------------------------ | -----: |
| `doc.root` of each document, the first time            | 4.69 s |
| the headings of each tree, the second time             | 0.02 s |
| the sections of each document, out of all              | 0.25 s |
| what encloses each section, out of all (the next case) | 1.67 s |

So it grows with the corpus, and every record written brings it nearer.

## Fix

Not built. Either the trees are asked for in a `beforeAll` with a time limit of its own, which says that the corpus is what is slow; or the
test reads a sample that does not grow (the documents of one folder of `fixed/`), with the floors of its first case moved to match. A higher
limit alone only moves the day.

## Verification

- [ ] The case takes less than half its limit on this repository's corpus.
