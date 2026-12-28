---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

An import rule whose glob is written with a folder's real name no longer passes over that folder when the glob
language reads the name as syntax. `notImportFrom('src/app/(staff)/**')` reads `(staff)` as a group and asks for
`src/app/staff/…`, so in every release so far it was green while a module imported a file of `src/app/(staff)`. The
same held for `[...rest]`, `[[...opt]]`, `(.)photo` and `{a,b}`: folder names of a Next.js App Router project.

**A check that was green can turn red, though you changed nothing.** Who:

- a rule with an import condition (`notImportFrom`, `notImportFromWithOptions`, `onlyHaveTypeImportsFrom`,
  `onlyImportFrom`, `dependOn`, `onlyBeImportedVia`) or an import predicate (`importFrom`, `notImportFrom`) whose glob
  is written like a path that exists, in the project or on disk under it, and does not match that path. A glob with a
  leading `!` counts by what it leaves out;
- a rule of absence over such a folder: `resideInFolder('src/app/(staff)/**').should().satisfy(notExist())`;
- a rule with an import glob that holds a group or braces, in a repository so large that the walk of the disk gives
  up (more than 500 000 entries outside build and vendor folders): it fails with the disk walk's finding, because it
  is not known whether a folder of that name is there.

The finding cannot be suppressed, and says what to write:

```
A glob of this rule's import condition misses the path it is written like: "(staff)" is read as pattern syntax and not as the characters of a name, so "src/app/(staff)/**" does not name "src/app/(staff)", which exists (2 paths of that name are missed). To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string). If the pattern is what you mean, write one glob for each path it stands for ("src/a/**" and "src/b/**" for "src/(a|b)/**"). …
```

The dead-glob finding of a selector gives the same escaped forms where it said to "match that level with `*`", which
selected fewer files than the folder holds.

A glob over a folder that is not there is left alone: "nothing imports `src/legacy/**`" still passes. Not covered
yet: a glob written with an import alias, `'@/app/(staff)/**'`. Escape the name there yourself; see "A folder whose
name holds glob characters" in `docs/core-concepts.md`.
