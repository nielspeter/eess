---
'@nielspeter/eess-binding': patch
'@nielspeter/eess': patch
'@nielspeter/eess-ts': patch
'@nielspeter/eess-md': patch
---

`--changed`, and `check({ diff: diffAware() })`, now keep the findings in a changed file whose name
git writes in quotes (bug 0812): a name with a letter outside ASCII (`café.ts`), a `"`, a `\` or a
control character. Up to eess-ts 1.0.5 (the kernel `@nielspeter/eess` and `@nielspeter/eess-binding`
1.0.4), such a run dropped **every finding** in that file: git writes the name as
`"caf\303\251.ts"`, and the filter took that text for the path. It printed that the findings were
"outside the N changed files", and `eess-ts check --changed` exited 0.

**A check that was green can turn red.** Who is affected: a run with `--changed` (or a `diff` from
`diffAware()`) on a branch that changes such a file. In eess-md it is a document with such a name.

**What to do now:** if your repository has files with such names, upgrade, then run the check once
without `--changed`: a finding it shows in one of them was hidden by every `--changed` run before. If
you set `core.quotePath` to `false` in git to work around this, you no longer need it for eess.

A changed file whose name starts or ends with a space is now kept too.

eess-mermaid, eess-gherkin and eess-crossvalidate get the fix through `@nielspeter/eess`.
