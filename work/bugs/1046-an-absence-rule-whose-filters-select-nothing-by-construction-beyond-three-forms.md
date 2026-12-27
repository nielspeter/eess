# Bug 1046: an absence rule whose filters select nothing by construction, beyond three forms

## Status

- **State:** Draft
- **Severity:** Medium. A false green: the rule's path filters can select no file whatever the project holds, so the rule of absence passes with `declaredEmpty` and can never fail. eess-py sees one form of it, an exclusion whose text is the selecting glob's own.
- **Origin:** review · the second and third looks of the enforcement review of pull request 464 (task 94 of [plan 0686](../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md))
- **Reported:** 2026-12-26

## Symptom

eess-py fails a rule of absence whose exclusion is written with the very text of a glob that selects (a leading `./` apart):
`reside_in(g).do_not_reside_in(g)`. Each of these selects nothing by construction too, and is green, with and without a
handler planted:

| the filters                                                          | why nothing is selected                                             |
| -------------------------------------------------------------------- | ------------------------------------------------------------------- |
| `do_not_reside_in("**")`, `reside_in("!**")`                         | every file is left out, but one under a name that starts with a dot |
| `reside_in("app/domain/**").do_not_reside_in("app/**")`              | the folder the selector lies in is left out                         |
| `reside_in("app/domain/rough.py").do_not_reside_in("app/domain/**")` | the file's folder is left out                                       |
| `reside_in("app/**").reside_in("tests/**")`                          | two selectors under different folders                               |
| `reside_in("app/domain/*.py").do_not_reside_in("app/domain/*")`      | the exclusion's last name covers the selector's                     |
| `reside_in("app/domain/**").do_not_reside_in("app/domain/**/*")`     | the same files by another text                                      |
| `reside_in("app/domain/**").do_not_reside_in("{app,b}/**")`          | the folder among alternatives                                       |
| `reside_in("*/clean/**").do_not_reside_in("*/**")`                   | a folder left out by a wildcard                                     |
| `reside_in("app/domain/**")` under `project(ignore=["app/**"])`      | the project's `ignore` covers the selection                         |

## What was tried, and why it is not built

Two readings of the texts were built for the first three rows, and each failed rules that can fail, with an unsuppressable
finding whose sentence ("it leaves out every file that … selects. It has not been enforcing anything") was false of them.

**Probe files** (two files of names no project has, asked of the exclusion) could not tell "all" from "all but". False red,
each finding what was planted where it looks: `reside_in("app/**").do_not_reside_in("app/**/!(conftest).py")`,
`do_not_reside_in("**/!(conftest).py")`, `…do_not_reside_in("app/**/[^_]*")`, `do_not_reside_in("!(tests)/**")`,
`…do_not_reside_in("app/{*,*/*}")`. These five are recorded in `cases/py-rules/absence`, green over a folder with nothing
planted and a finding over one with a handler planted, and must stay so.

**Three forms of the texts** (the exclusion is `**`; it is the selector's own text; it is `P/**` for a path `P` written
out that the selector's text begins with), with a guard that a selector naming a dot name is covered by neither the first
nor the third, since `**` passes over such a name. The guard asked whether a segment of the selector begins with a dot, and
a glob reaches a dot file four other ways. False red with `do_not_reside_in("**")` and with `do_not_reside_in("app/**")`,
each finding the handler in `app/.secret.py` once one is there: the selectors `app/{.secret,nothere}.py`, `app/[.]secret.py`,
`app/\.secret.py`, `app/@(.secret|x).py`, and with `**` also `app/?(.)secret.py`: nine rules.

What held in the third look, for whoever builds this: the five "all but" rules; the selector's own text, true in every
case built (two selectors of which one equals the exclusion; equal after a leading `./`; equal for a file and for a dot
file); and of the third form, apart from dot names, `app/**` over `app/sub/**` red and true, `test/**` against `tests/**`
not covered, a brace that leaves `P` (`{app/sub,tests}/**`) not covered, `ap?/**` and `app/**/*` not the form.

## Root cause

Whether one glob covers another is a question about what the two globs match, and both attempts answered it from their texts,
with a third reading of a glob's text beside the glob reader's own. Every such reading is narrower than the reader in some
spelling, and where it is narrower it says "all" of what the reader does not leave out. Whoever takes this asks the glob
reader, not the text.

## Fix

Not designed. A containment of globs by the kernel's reader that is sound: it may answer "not known", and then nothing is
said. Written once in the kernel, for eess-md's scopes too.

## Verification

- [ ] Each row of the table is a selector at fault of a rule of absence; the five "all but" rules stay green with nothing planted and find what is planted; the nine dot-file rules are green with nothing planted and find `app/.secret.py` once a handler is there.
