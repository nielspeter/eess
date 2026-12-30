# Bug 1250: a ban on a package passes what is below it, and says nothing

## Status

- **State:** Draft. Reproduced through the public door on `@nielspeter/eess-ts` 1.3.0 (`@nielspeter/eess` 1.2.0, `eess-binding` 1.4.0, from npm, Node 24). No red test is written.
- **Severity:** Medium. A false green, in released code: the ban does what its glob says, and the reader is not told that this is less than the package. No project is known to have been passed by it.
- **Origin:** self-found · [bug 1240](./fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md), 2026-12-30
- **Reported:** 2026-12-30

## Symptom

One file imports `knex`, one `knex/lib/a`, one `fs`, one `fs/promises`:

| the rule                   | finds                |
| -------------------------- | -------------------- |
| `notImportFrom('knex')`    | `knex` alone         |
| `notImportFrom('knex/**')` | `knex`, `knex/lib/a` |
| `notImportFrom('fs')`      | `fs` alone           |
| `notImportFrom('fs/**')`   | `fs`, `fs/promises`  |

eess-py's `not_import(modules_named("os"))` finds `import os.path` too: there it is a module's name, and what is below it comes with it.

## Root cause

What is written is a glob, and a glob without a star is one name. That is right, and [bug 1240](./fixed/1240-a-ban-on-fs-passes-node-fs-and-the-other-way.md) says why it stays: `onlyImportFrom('path')` is not to let `path/win32` in. What is missing is a word about it.

## Fix

Not designed. It is close to [bug 1207](./fixed/1207-an-import-glob-that-names-a-folder-or-a-scope-without-its-stars-bans-nothing.md), whose finding is for a glob that no import meets. Here an import may meet it, and another below it passes. So the fact to tell is: the ban names a package, an import that it judged is of a path below that package, and
no other glob of the rule finds it. Whether that is a finding or a line of `eess-ts doctor` is to be decided, with a count over real rules first: a rule may mean the one name.

## Verification

- [ ] Red test written first, through the public door: the table above, and a rule that lists `'knex', 'knex/**'` stays as it is.
