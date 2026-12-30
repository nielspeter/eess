---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': minor
'@nielspeter/eess-ts': minor
---

**A check that was green can turn red**: `notImportFrom('src/infra')` passed over every import from the folder `src/infra`, and said nothing (bug 1207). An import leads to a file and the glob names a folder, so it matched none; `notImportFrom('@acme')` matched no import of a package of that scope either. A rule that passes because of such a glob fails now, and says what to write:

```
A glob of this rule's import condition names a folder, and an import leads to a file: "src/infra" matches
the folder "src/infra", which exists, and no file, so it finds no import of what is in it. To name what is
in it, write "src/infra/**" (as it is written in a rule file's string). If a package is meant, write its
name.
```

It is one finding for each such glob, and no baseline or comment takes it away. While it stands, the rule's other findings are not shown. Do what it says: write the glob that it gives, or, for a `'!src/infra'` beside another glob of `onlyImportFrom()`, add a step that forbids the folder. If the rule then finds imports, they were there before, and the rule did not see them.

You are affected where such a glob is in `notImportFrom()`, `notImportFromWithOptions()`, `onlyHaveTypeImportsFrom()`, `mustNotDependOn()` or `typeOnlyFrom()`, in `importFrom()` in `.that()`, or in a `'!…'` of `onlyImportFrom()`. The `restrictedPackages` of `layeredArchitecture()` are not asked. Two forms are told: the path of a folder that is there, from the project's folder (`'src/infra'`), and a scope alone (`'@acme'`). An alias that only your bundler knows, `'@components'`, is read as a scope; there `'@components/**'` is what finds its imports.

What a glob matches is as it was, and nothing is said where an import may be written as the glob is: `'**/infra'`, which finds `from '@acme/kit/infra'`; a path that starts as a package in your `package.json` or `node_modules` does, or as a module of Node; one that your `paths`, your `baseUrl` or a `declare module` gives. Nor of a pair that says a thing twice, `'@acme', '@acme/**'`, nor of a folder beside its own index, `'src/infra', 'src/infra/index.ts'`.

In eess-ts of any version 1: the engine does this, so an eess-ts that you do not update has it too, once its kernel is this one.
