# Bug 1209: each of the two `baseline` commands writes over the other's list

## Status

- **State:** Draft. Reproduced on `@nielspeter/eess-ts` 1.3.0 and eess-py 1.1.2 as released, in one folder with a rule of each. No red test is written.
- **Severity:** Medium. No finding is hidden: the next check with the lost list is red and says whose file it is. What is lost is the list of what was accepted, in a project that uses both dialects and names no file.
- **Origin:** self-found · the comparison of eess-ts and eess-py, 2026-12-30
- **Reported:** 2026-12-30

## Symptom

`eess-ts baseline <rules>` and `eess baseline <rules.py>` both write `arch-baseline.json` where no `--output` is given. In one folder, one after the other:

| the command                                                  | the answer                                                                                                                                                                                       |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `eess-ts baseline arch.rules.mjs`                            | "Baseline created: 1 entry accepted", exit 0                                                                                                                                                     |
| `eess baseline arch_rules.py`                                | **"Baseline updated: 1 → 1 entry (+1, −1). No entry survived: every prior identity is gone and every entry written is new, so this delta does not tell you what changed in your code."**, exit 0 |
| `eess-ts check arch.rules.mjs --baseline arch-baseline.json` | exit 1: the file "was not written by eess-ts", from an error that nothing caught, with Node's own trace above and below it                                                                       |
| the same three, the dialects changed about                   | the same: the second `baseline` exits 0 over the other's list, and `eess check` is red with the finding `eess: baseline`                                                                         |

Each refusal then says how to mend it: write this command's own baseline, **with `--output` and the path of the same file**. Whoever follows it writes over the other's list again, and the two take turns.

## Root cause

The two files have different identities, and since [plan 1063](../plans/completed/1063-a-baseline-for-rules-written-in-python.md) each **reader** refuses the other's file by name (eess-py's says `"identity": "file-and-count"`). The **writers** were not asked: each takes what is there for an older list of its own, and says that no entry survived.

## Fix

Not built. The writer asks what the reader asks: over a file of the other identity it writes nothing, says whose list is there, and names another file to write (`--output`). The readers' advice names another file too. Both default names may then stay, so no project that uses one dialect sees a change.

Two default names would be the other way. It is not proposed: it moves the file of every project that has one.

## Verification

- [ ] Red test written first: the table above, in both orders, through both commands. The file is as it was after the second.
- [ ] The advice of each refusal, followed as written, leaves both lists.
