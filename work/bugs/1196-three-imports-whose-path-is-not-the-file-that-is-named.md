# Bug 1196: three imports have a path that is not the file they name

## Status

- **State:** Draft. Reproduced after the fix of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md). No red test is written.
- **Severity:** Low. Each is a false green for a glob on the file's name; the first is as in 1.2.0, the others are rare names.
- **Origin:** the review of [bug 1189](./fixed/1189-a-path-glob-finds-no-import-that-leads-to-no-source-file.md), 2026-12-29
- **Reported:** 2026-12-29

## Symptom

| the import                                             | its path         | what no longer finds it               |
| ------------------------------------------------------ | ---------------- | ------------------------------------- |
| `./typed.css` beside `typed.css.d.ts`, under `bundler` | `typed.css.d.ts` | `**/*.css`                            |
| `./a#b.css`, where `a#b.css` stands                    | `a`              | `**/*.css`                            |
| `./` and `../x/`, where no `index` file stands         | ends in `/`      | `**/ui` and `src/ui`, not `src/ui/**` |

## Root cause

The first is the file that the resolver gives, a declaration file. The second takes what follows a `#` for a fragment, as a bundler does with `./a.svg#icon`. The third keeps the slash of the import.

## Fix

Not designed. The first wants a decision: whether an import is known by the file it names, by its declaration file, or by both.

## Verification

- [ ] Red test written first, through the public door: the table above.

Deferred: none
