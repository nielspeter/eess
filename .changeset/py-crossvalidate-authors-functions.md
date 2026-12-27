---
'@nielspeter/eess': none
'@nielspeter/eess-crossvalidate': none
---

eess-crossvalidate's `table_er_agree(entity=…)` and `scenario_citations_resolve(extract=…)` are judged from Python (plan 0686,
task 120, its first part): the function of the author's is asked through the runtime that every dialect's rules use
(`eess._functions`), and whatever it raises, or answers that its place does not take, refuses the call by name. Each call is
written in TypeScript too, over the same files, and both are held to one file of answers. Nothing changes for TypeScript, and
nothing is published. To carry to the first release: `eess-crossvalidate` needs the `eess` that has `Reader.takes` and
`preset(plan=)`, and its range is still `eess>=1.0.4,<2` (bug 1033).
