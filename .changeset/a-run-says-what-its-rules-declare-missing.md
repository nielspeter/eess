---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
'eess-py': minor
---

A run says what its rules declare missing, and eess-py declares a glob of `files()` (plan 1248).

**Every run lists what is declared**, on the terminal, in `--format github` and among the `notes` of `--format json`:

```
  the rules declare missing: `src/legacy/**` (`layers/no-legacy`)
```

In `--format json` the rule's entry in `rules` has `declaredMissing`. Such an entry has no `of` in eess-ts. In a test, `declaredMissing` is on what `violations()` answers, and `finishPreset()` keeps it. `eess-ts doctor` and `diagnose()` do not tell of a layer that is declared, and its site in `globs()` says so.

**In eess-py**, `.expect_missing()` takes a glob of `files()` as well as a name:

```python
modules(p).should().not_import(files("app/legacy/**")).expect_missing("app/legacy/**")
modules(p).should().not_import(files("app/v1/**")).expect_missing("app/v1/**", not_="app/v2")
```

Such a glob failed the rule until now, with no way to say that it is meant; the finding names the declaration. A wrong declaration fails the rule as well: where no `files()` has the glob, where a file or a folder is there, and where a name one letter off is. `declaredMissing` in eess-py's JSON has each declared text, with 0 where no import was let by on it; until now it had only those with a count.

**In both languages a declaration fails where it hides what is there**: `.expectMissing('legacy/**')` with a `src/legacy`, or `'packages/a/src/legacy/**'` in the project of `packages/a`. A glob is read from the project's folder, so the ban reaches none of it. The finding says what to write, and `not` takes a glob where another folder of that name is right: `{ not: '**/legacy/**' }`.

**eess-py says of a glob that is written from a source root what to write instead**: `files("shop/legacy/**")` for `src/shop/legacy`, a folder's path or a module's name too. A check that was green can turn red: a rule that `reside_in("shop/legacy/**")` should not exist passed while `src/shop/legacy` was there.
