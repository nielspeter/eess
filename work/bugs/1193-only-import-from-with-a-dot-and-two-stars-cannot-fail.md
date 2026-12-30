# Bug 1193: `onlyImportFrom('./**')` and `dependOn('./**')` cannot fail

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0, 0.16.0 and after the fix of
  [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md). No red test is written.
- **Severity:** Medium. **A check that cannot fail**, in released code, in every version, for a glob that reads as a real rule: "import only from your own folder and below".
- **Origin:** the review of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

`src/ui/page.ts` has `import { c } from '../db/client'`:

| the rule                                                                        | the answer         |
| ------------------------------------------------------------------------------- | ------------------ |
| `modules(p).that().resideInFolder('src/ui/**').should().onlyImportFrom('./**')` | **green**          |
| the same with `onlyImportFrom('src/ui/**')`                                     | reports the import |

`onlyImportFrom('./**/*')` and `dependOn('./**')` are the same: every import meets the glob. (`'../**'` is not: no path has a `..`, so it reports every import.) Until [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) the rule still reported an import that leads to no source
file, as `./a.css` or a typo; now it reports nothing at all.

## Root cause

A glob is asked of the path that an import leads to, and a `./` at its start is taken off first, so `./**` is `**`: every path. It is the mirror of
[bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md): there a glob matched less than its letters say and a finding tells of it, here it matches more and nothing does.

## Fix

Not designed. The finding of [bug 1181](./fixed/1181-an-import-glob-that-starts-with-a-dot-and-has-a-star-matches-no-import-as-written.md) is the place for it: a glob that is every path once its `./` is off is told, with the glob to write (`src/ui/**`). To be measured first: how many rules at hand write it.

## Verification

- [ ] Red test written first, through the public door: the table above, for `onlyImportFrom()` and `dependOn()`.

Deferred: none
