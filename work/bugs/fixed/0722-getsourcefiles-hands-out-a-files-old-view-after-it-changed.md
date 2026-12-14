# Bug 0722: getSourceFiles() hands out a file's old view after the file changed

## Status

- **State:** Fixed — 2026-12-14, on `fix/0716-0705-project-fingerprint`, by the design
  [spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md) decided: the views outside a rule are kept per project with the content
  of the read they came from, and made again when the engine answers another.
- **Severity:** High — a caller reads a file's old text, statements and nodes from a list whose paths
  are the disk's: a check over the files' contents passes on code that is gone.
- **Origin:** self-found · enforcement review of [bug 0720](./0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md).
- **Reported:** 2026-12-14 · **Fixed:** 2026-12-14

## Symptom

`p.getSourceFiles()`, each file's text read; `src/a.ts` edited and `src/c.ts` added; two seconds; then
`p.getSourceFiles()` again. The second list names `src/c.ts`, as a fresh process does, but its
`src/a.ts` is still `export const a = 1\n` with one statement, where a fresh process reads the edited
text with two (the review's `rev-enf/texts.mjs`, on 1.0.1's engine and on the fix of bugs [0716](./0716-eess-tss-shared-project-read-stays-stale-after-a-change-only-resolution-sees.md) and
[0705](./0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md) alike).

## Root cause

The host keeps a project's views outside any rule (`outsideViews`, `nativeProjectFiles`,
`packages/ts/src/native-collect.ts`) until `resetProjectCache()`, and asks the engine only for the views
of paths it holds none of: a held path's view is handed out whatever the engine read since. Inside a
rule the handle's views (`Views`) are kept the same way; there a file re-sent with another text made
the host refuse the project's files, which is what [bug 0720](./0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md)'s first build ran into.

## Fix

One cause with [bug 0720](./0720-a-links-kept-project-read-is-handed-to-every-later-rule-unchecked.md): a view not tied to the read it came from. Built with its design
([spike 0726](../../spikes/0726-how-a-host-view-is-tied-to-the-read-it-came-from.md), option (a)):

- **The list names its read.** `projectFiles` answers the content of the read its list came from
  (`"content"`, a hash of the read's paths, texts and options).
- **The views outside a rule are of one read.** `nativeProjectFiles` (`packages/ts/src/native-collect.ts`)
  keeps each project's record of views with that content, and makes a new record, its views and
  stand-ins all, when the engine answers another; a stand-in a caller kept from the old list asks
  for its view under the old content and is refused by name ("the project changed on the disk since
  getSourceFiles() listed it: list its files again").
- **A view is taken from the handle only if it is of the same read** (`Views.takeFrom`): a view a
  rule's call back was sent of an older read is not handed out.
- **The views are the read's.** Each batch of views names the project, and the engine serves a file
  its read holds from that read (`fileViews`); an answer of another content is refused.

What it costs on `packages/ts/src` (133 files, three runs): a held call as before (0.6 to 1.3 ms); the
first call after a change 94 to 98 ms with the new text, against 21 to 23 ms with the old; within
two seconds of a change, held calls fetch no view again (20 ms, as before). The build report has the
rest.

## Verification

- [x] Red first, through `getSourceFiles()`, on 1.0.1's engine and on this branch's engine before the
      fix: `packages/ts/tests/native-view-follows-the-read.test.ts`, an edited file's text and an
      added file after the list, as a fresh process reads them; a view a rule's call back held of an
      older read not handed out; within two seconds of a change, the changed views asked for once,
      then none.
- [x] The refusal of a file of an older list read after a change ("… list its files again"), and a
      file of a list read with no change answered, both tested (added after the reviews).
- [x] Each guard broken by hand and seen red: the record kept across reads, the view taken from the
      handle whatever its read, `fetchPaths`' check of the read its views came from.
- [x] `npm run validate`'s parts as recorded in the build report.

Deferred: a file the engine sends no view of, handed from a ts-morph project kept until
`resetProjectCache()` → [bug 0729](../0729-a-file-the-engine-sends-no-view-of-is-handed-from-before-it-changed.md) (the enforcement review).
