---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

`eess-ts doctor` and `diagnose()` tell of a ban that forbids nothing, and `explain` shows what a rule declares missing (plan 1248).

**A check that was green can turn red**: `doctor` exits 1, and `diagnose()` has a finding of the kind `dead-glob` with the position `condition`, where nothing meets a glob in `notImportFrom()` or `onlyHaveTypeImportsFrom()`: no file that the project reads, no import of it, no installed package and no file on disk. Such a rule passes for good, whether the folder is gone or its name is misspelt:

```
nothing meets "src/infar/**", so the rule forbids nothing by it: … "src/infra" is there (src/infra): if it is meant, write
"src/infra/**". If it is right that nothing is there, not yet or no longer, declare it:
.expectMissing('src/infar/**', { not: 'src/infra' }).
```

A ban on a package is not told, installed or not: one name (`knex`, `eslint-*`), a scope (`@vendor/**`), or a path that begins with a name that no folder has (`moment/locale/**`).

**Who is affected:** you run `doctor` in CI, or have a test that `diagnose(rules)` is empty. `check`, `.check()` and `checkAll()` say what they said.

**What to do:** correct the glob, or declare it with `.expectMissing()`, which this release has too.

`doctor` counts at the end what keeps the other globs alive, and lists each that only a file on disk meets, one that the project does not read: another checkout may not have it. In `--format json` that is `targets`, there where a rule forbids an import by a glob.

`explain` shows a rule's `.expectMissing()`: `declaredMissing` in the JSON and in what `describeRule()` answers, and after the rule in the Markdown table and the agent's block. A rule that declares nothing reads as before.
