# Bug 1195: an import by a `paths` alias that leads to no source file has no path

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.2.0, 0.16.0 and after the fix of
  [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md). No red test is written.
- **Severity:** Medium. A false green, in released code, in every version, and a false red the other way. In a project with an alias, `@/ui/a.css` is the usual way to write such an import.
- **Origin:** the review of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), 2026-12-29. That record names it as a limit
- **Reported:** 2026-12-29

## Symptom

With `"paths": { "@/*": ["./src/*"] }`, `import '@/ui/a.css'` in `src/db/alias.ts`:

| the rule                                     | the answer                                                        |
| -------------------------------------------- | ----------------------------------------------------------------- |
| `notImportFrom('src/ui/**')`                 | **green**                                                         |
| `notImportFrom('@/ui/**')` or `('**/*.css')` | reports the import                                                |
| `onlyImportFrom('src/ui/**')` over `src/ui`  | **reports** `import '@/ui/a.css'` of the folder's own style sheet |

`strictBoundaries()` reports a feature's own `@/features/a/a.css` in the same way. A TypeScript file by the same alias is known by its path: the resolver finds it.

A name of the package's `imports` (`#x`) for such a file has its path under `node16` and its text alone under `bundler`.

## Root cause

Since [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md) a relative import of no source file has the path that its letters lead to. A name with no dot has no such path of its own: which `paths` pattern it meets is the resolver's to say, and the resolver answers with a file or nothing.

## Fix

Not designed. The pattern of `paths` that TypeScript would take gives the path, where the file is there. What to say where two targets are listed and neither is there is to be decided.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
