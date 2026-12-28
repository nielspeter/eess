---
'@nielspeter/eess': minor
'@nielspeter/eess-crossvalidate': minor
'@nielspeter/eess-md': minor
'@nielspeter/eess-gherkin': minor
'@nielspeter/eess-mermaid': minor
---

`correspondence()` and `files()` in Python (plan 1075). The kernel's own rule is written in Python as it reads
in TypeScript: `correspondence(left=, right=, key_by=, match_by=, suggest=)` with `be_complete()` and
`preserve_relations()`, each side a selection (`SelectionDict`: its `elements`, its `label` and `identify`), and
eess-crossvalidate's `files()` makes a selection of the files a glob names. It is a rule like any other, judged
by `check()`, `warn()`, `violations()` and `eess check`. A function of the author's in it answers of every
element it is asked about: what it raises, `CannotJudge` too, and an answer of another kind refuse the rule by
name, and no element is passed over for it.

A side may be what a rule selects: `select(label=, identify=)` among the filters of eess-md's, eess-gherkin's and
eess-mermaid's rules hands back the elements they admit, each the dialect's own record, and refuses by name where
a filter cannot judge one.

Nothing of the npm packages changes: the builders are Python's. The versions move because a Python
distribution has the version of the npm package it belongs to: `eess` gains the rule, `eess-crossvalidate`
gains `files()`, eess-md, eess-gherkin and eess-mermaid gain `select()`, and each dialect hands the kernel's new names on (`SelectionDict` and `ElementInfo` are
`eess`'s now, where eess-md had its own of the same shape), so each needs the kernel that has them.
