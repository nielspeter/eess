# Bug 0722: getSourceFiles() hands out a file's old view after the file changed

## Status

- **State:** Draft — measured by the enforcement review of [bug 0720](./fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s first build, 2026-12-14, on 1.0.1's engine and on that build alike.
- **Severity:** High — a caller reads a file's old text, statements and nodes from a list whose paths
  are the disk's: a check over the files' contents passes on code that is gone.
- **Origin:** self-found · enforcement review of [bug 0720](./fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md).
- **Reported:** 2026-12-14

## Symptom

`p.getSourceFiles()`, each file's text read; `src/a.ts` edited and `src/c.ts` added; two seconds; then
`p.getSourceFiles()` again. The second list names `src/c.ts`, as a fresh process does, but its
`src/a.ts` is still `export const a = 1\n` with one statement, where a fresh process reads the edited
text with two (the review's `rev-enf/texts.mjs`, on 1.0.1's engine and on the fix of bugs [0716](./fixed/0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md) and
[0705](./fixed/0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md) alike).

## Root cause

The host keeps a project's views outside any rule (`outsideViews`, `nativeProjectFiles`,
`packages/ts/src/native-collect.ts`) until `resetProjectCache()`, and asks the engine only for the views
of paths it holds none of: a held path's view is handed out whatever the engine read since. Inside a
rule the handle's views (`Views`) are kept the same way; there a file re-sent with another text made
the host refuse the project's files, which is what [bug 0720](./fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s first build ran into.

## Fix

To decide, with [bug 0720](./fixed/0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s host half: a held view is handed out only while it is a view
of the read the engine answers now (the engine names its read in the answer, or names the paths whose
held version is no longer the read's), and fetched again otherwise.

## Verification

- [ ] Red first, through `getSourceFiles()`: an edited file's text, after the list, is a fresh
      process's.
- [ ] `npm run validate` green.

Deferred: none
