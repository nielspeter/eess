---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

An import rule whose glob is written with a folder's real name no longer passes over that folder when the glob
language reads the name as syntax (bug 1118). `notImportFrom('src/app/(staff)/**')` reads `(staff)` as a group
and asks for `src/app/staff/…`; in every release so far the rule examined its modules, found nothing and was
green while a module imported a file of `src/app/(staff)`. The same holds for `[...rest]`, `[[...opt]]`,
`(.)photo` and `{a,b}`: the folder names of a Next.js App Router project.

**A check that was green can turn red, though you changed nothing.** Who: a rule whose import condition
(`notImportFrom`, `notImportFromWithOptions`, `onlyHaveTypeImportsFrom`, `onlyImportFrom`, `dependOn`,
`onlyBeImportedVia`) holds a glob that is written like a path that exists, in the project or on disk under it,
and does not match that path. The rule now fails with one finding for each such glob, which cannot be
suppressed and says what to write:

```
This rule's condition cannot fail for the path its glob is written like: "(staff)" is read as pattern syntax and not as the characters of a name, so "src/app/(staff)/**" does not match "src/app/(staff)", which exists (2 paths there that this glob misses). To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string). This finding cannot be suppressed: …
```

A glob over a folder that is not there is left alone, as before: "nothing imports `src/legacy/**`" still
passes after the folder is deleted, and a package's name or a `node_modules` path is not asked of the disk.
Nothing changes for a glob the pattern happens to match as written (`[slug]`, `@slot`), nor for a group that
is meant as one (`src/(a|b)/**`).

A selector that can never match for the same reason (`resideInFolder('src/app/(staff)/**')`) was already a
finding; it now gives the escaped forms where it said to "match that level with `*`", which selected fewer
files than the folder holds (part of bug 1119). One more check turns red here: a rule of absence over such a
selector, `resideInFolder('src/app/(staff)/**').should().satisfy(notExist())`, passed while the folder held
modules, and is now that finding.

Where the folder could only be on disk outside the project and the walk of the disk gives up (more than 500 000
entries outside build and vendor folders), the rule fails with the disk walk's finding instead of passing. A
glob written with `\\` is not asked of the disk.

`docs/core-concepts.md` has a new part, "A folder whose name holds glob characters".
