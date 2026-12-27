# Bug 0937: a name that is not UTF-8 is refused without being told

## Status

- **State:** Draft
- **Severity:** Low — a folder, a file or a text that no one writes on purpose. Each is refused, in both languages; none passes.
- **Origin:** self-found · the second review of task 82's part b1 in [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md), its item 9
- **Reported:** 2026-12-23

## Symptom

eess-md, with the same library, from Python and from TypeScript (2026-12-23). `\xe9` is the byte of an `é` in Latin-1, which is no UTF-8; `\ud800` is half of a surrogate pair.

| what                                                          | from Python                                                    | from TypeScript                                                                |
| ------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `corpus()` run from the folder `caf\xe9`, or with it as `cwd` | refused: `a request that holds half of a surrogate pair alone` | read as `caf�`, so nothing is loaded, and the rule is red: `loaded zero units` |
| a folder or a file so named under a root                      | refused: `docs/caf�/b.md could not be read`                    | `ENOENT: no such file or directory, open '…/docs/caf�/b.md'`                   |
| `corpus_from_text()` with `\ud800` in a text or in a path     | refused: `a request that holds half of a surrogate pair alone` | the same                                                                       |
| a step given a text with `\ud800`                             | refused, the same words, when the rule is judged               | the same                                                                       |

The words name neither the folder, the text nor the character, and end in a number that no author can look up (`finding 5410`).

## Root cause

A request is JSON, and the seam declines one with half a pair (`operation-not-read`), whatever holds it. Python has a name it cannot decode as `\udce9` (`surrogateescape`), so its
request holds one; Node has replaced it already. The engine's own walk writes such a name with `U+FFFD` and then does not find the file.

## Fix

Not built. In Python, `corpus()` and `corpus_from_text()` can say it before they ask, for they have the folder, the paths and the texts: which one, where in it, and what to do
(rename the folder; write the text's character whole). For what a walk finds, the engine can say that the name is not UTF-8.

## Verification

- [ ] Each row of the table from Python, refused with the folder, the path or the text named: `packages/md/python/tests/test_md_judged.py`, red before the fix.
