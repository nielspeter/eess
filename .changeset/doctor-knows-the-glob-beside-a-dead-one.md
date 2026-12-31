---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

`eess-ts doctor` and `diagnose()` no longer tell you to write a glob that the same rule has already (bug 1278).

- **A module in each of its endings** is no finding: `notImportFrom('**/src/db/db.js', '**/src/db/db.ts')` where `db.ts` is there. A glob is read against the file that an import leads to, so the first of them meets nothing, and the second does the work. `'**/db.{js,ts}'` was no finding either. In `targets` the ground of such a glob is `not-asked`.
- **Any other glob that nothing meets** is a finding as before. Where the rule forbids what it would offer already, it says that this one can go: `"src/infra" is there (src/infra), and the rule forbids "src/infra/**" too: if it is meant, this glob can go.`

A glob counts as beside another only where its step is as strict: one in `onlyHaveTypeImportsFrom()` does not stand for one in `notImportFrom()`. What `check` finds is as it was.
