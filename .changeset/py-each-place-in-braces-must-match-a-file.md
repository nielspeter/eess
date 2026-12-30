---
'eess-py': minor
'@nielspeter/eess-binding': minor
---

**A check that was green can turn red: each place in a glob's braces must match a file** (bug 1241). Where the folder is `app/domain`, `reside_in("app/{domian,legacy}/**")` judged `app/legacy` alone and said nothing. `not_import(files("app/{infar,legacy}/**"))` passed every import of `app/infra`. Both fail now, and say which place it is:

```
this rule's "app/domian/**", from the braces of reside_in("app/{domian,legacy}/**"), matches no file, so it selects nothing — no file under the project's root has such a path: a segment is misspelt, or names what is not there; near it is `app/domain`
```

A glob of which no place matches a file failed before, and fails with the same words. No waiver applies to the finding.

**Who is affected:** a rule with braces in `reside_in`, or in `files(…)` that `not_import` forbids, of which one place is misspelt, or is not there in your project. Correct it, or take it out of the braces; where one name is left, write that name without braces: `reside_in("app/legacy/**")`. Where a folder may be missing in one of the projects that share the rule, write the group, `reside_in("@(src|lib)/**")`: a name that is misspelt in it is then not told. Of two real projects one writes braces: 23 times, with 206 places, and each matches a file. The first run after the upgrade names yours, if you have one.

**What stays green:** a place that is not there in `do_not_reside_in`, in the project's `ignore` or in `files(…)` that `only_import` allows; the ending of a file, `*.{py,pyi}`, which is whichever there is; two braces of which one pair is not there, as `app/{api,web}/{views,forms}.py` with no `app/web/forms.py`; and a rule of `.should().not_exist()` or `.expect_empty()`, which is told nothing of a folder that is not there, in braces as without.
