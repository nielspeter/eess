# Bug 1043: a glob written almost right passes a rule of absence in eess-py

## Status

- **State:** Draft
- **Severity:** Low. A false green that eess-ts and eess-md share for their own forms: the glob matches no file, the rule of absence passes with `declaredEmpty`, and the files it was written for are there. eess-py already finds five such forms by writing the glob another way and matching again; these are the ones it does not.
- **Origin:** review · the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)), its should-fix 4 and two of its small findings
- **Reported:** 2026-12-26

## Symptom

Each under `.should().not_exist()` is green over a project where the glob written as the last column says matches kept files:

| the glob                               | what was meant                                                                                                                                                                                         |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `**/domain`, `**/domain/`              | a folder named by a wildcard: `**/domain/**` (the folder check asks only a glob with no wildcard)                                                                                                      |
| `domain/**`                            | a folder under another: `**/domain/**`                                                                                                                                                                 |
| `app/domain/model`                     | the file: `app/domain/model.py`                                                                                                                                                                        |
| `App/domain/**`                        | another letter case: `app/domain/**`. On macOS the import works and the glob does not                                                                                                                  |
| `**/*.pyi`, `**/*.txt`, `scripts/tool` | files eess-py never reads as Python by their name (a stub, a text, a script with no suffix): no rule pins whether such a glob is at fault                                                              |
| `app/**` over `app/.secret.py`         | a file whose name starts with a dot is kept by the walk and passed over by `*` and `**`, in every filter; under a rule of absence that reads as a pass. `**/x.py` likewise does not see `.hidden/x.py` |

Added 2026-12-27 by the review of the pull request that fixed
[bug 1053](fixed/1053-three-dead-globs-about-a-folder-left-out-are-read-as-names-of-nothing.md), each green over a
kept folder and over a folder the walk leaves out alike:

- **Two mistakes at once:** a folder's name with `\` between its parts and no `/**` (`app\domain`, `env\lib`,
  `node_modules\p`, `env\lib\`). Either mistake alone is red, with a sentence that leads to the other being seen; the
  folder's question is not asked of the glob with its `\` written as `/`.
- **A folder's name with a glob character escaped** (`\[x\]`, `a\*b` beside folders named `[x]` and `a*b`): the text is
  compared as a path as it is written; unescaped, both are red.
- **A trailing `.` or `..`** (`env/.`, `env/lib/..`): the text's fault asks for `/./` and `../`, and neither is there.

Built with task 94, and so not among them: a folder's name with no wildcard, a path from the working directory, a module's
name (`app.domain`), `\\` for `/`, a `*` that names a dot file by the rest of its name.

## Root cause

`why_dead` (`native/crates/eess-py-native/src/globs.rs`) and the evaluator's `diagnosed` try a fixed list of rewrites.
Each form above is one more of the same method: write the glob the other way, match it against the files the walk kept, and
say what to write.

## Fix

Not built. One rewrite for each row that is decided to be a fault, in the engine and the evaluator, with a recorded rule and a
sabotage row each; the last two rows want a decision first (what a glob that can only name unread files means, and whether a
dot file is said beside a green).

## Verification

- [ ] A recorded rule of absence for each form decided to be a fault, red by the selector's finding with what to write.
