# Bug 1260: a `!` glob beside another in `onlyImportFrom()` takes nothing out

## Status

- **State:** Draft. Reproduced through the public door on eess-ts 1.3.0. No red test is written.
- **Severity:** High. **A false green**, in released code, for a list that reads as a real rule: `onlyImportFrom('src/**', '!src/infra/**')` reads as "from `src`, but not from `src/infra`", and an import from `src/infra` passes.
- **Origin:** a review of the branch of [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md), 2026-12-30
- **Reported:** 2026-12-30

## Symptom

A module that imports `../infra/db.js`, on eess-ts 1.3.0:

| the rule                                    | the answer  |
| ------------------------------------------- | ----------- |
| `onlyImportFrom('!src/infra/**')`           | found 1     |
| `onlyImportFrom('src/**', '!src/infra/**')` | **found 0** |
| `onlyImportFrom('src/!(infra)/**')`         | found 1     |

No rule of this repository or of three real projects has it today: of their 1,252 requests, 3 hold an `onlyImportFrom()`, and none of these has a `!`.

**What to write today**, two steps, tried on eess-ts 1.3.0:

```ts
modules(p).should().onlyImportFrom('src/**').andShould().notImportFrom('src/infra/**')
```

`onlyImportFrom('src/!(infra)/**')` finds the import too, and it finds more than was meant: it refuses `src/infra2` as well, for picomatch reads `!(infra)` before a `/` as no name that starts with `infra`.

## Root cause

An import is allowed where any one of the globs matches it, and `!src/infra/**` matches everything but `src/infra`. So a second glob can only allow more: `src/**` allows what the `!` was to take out. Two `!` globs allow everything between them, for each allows what the other names.

## Fix

Not decided. Either the list is read as people read it, a `!` taking out of what the others allow, which changes what a green rule means and so is for a 2.0; or a `!` beside another glob is a finding that says to write the two steps above. The finding of [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md) says it for the one form that it is asked of, `!src/infra` with no `/**`.

## Verification

- [ ] Red test written first, through the public door.
