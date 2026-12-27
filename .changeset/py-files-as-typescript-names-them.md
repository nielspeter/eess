---
'@nielspeter/eess': none
'@nielspeter/eess-md': none
'@nielspeter/eess-gherkin': none
'@nielspeter/eess-mermaid': none
'@nielspeter/eess-crossvalidate': none
'@nielspeter/eess-binding': none
---

A finding of a rule written in Python over `corpus(cwd="docs")` or `features(cwd="specs")` names its file as the same rule in
TypeScript does, `docs/a.md`, so an exclusion by file does the same in both (plan 0686, task 82, bug 0981). After the process has
moved to another folder, it is named from there: `../a/docs/a.md`.

The kernel reads the comments that waive such a finding from the folder the request names (`cwd`), where it read them from the
folder the process stood in. Every request the TypeScript packages send names `process.cwd()`, so nothing changes for a rule
written in TypeScript.
