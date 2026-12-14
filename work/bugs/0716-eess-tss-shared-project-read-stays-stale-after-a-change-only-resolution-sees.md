# Bug 0716: eess-ts's shared project read stays stale after a change only resolution sees

## Status

- **State:** Draft — measured by [spike 0714](../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md) (finding 4), 2026-12-14.
- **Severity:** High — a rule and its caller both judge a project as it was before a file appeared that
  changes how an import resolves, where a fresh process sees the new file: a rule can pass on a project
  it no longer describes.
- **Origin:** self-found · [spike 0714](../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md); present in 1.0.1.
- **Reported:** 2026-12-14

## Symptom

After a rule has run on a project, creating a file that only module resolution sees (`lib/e.ts` beside a
resolved `lib/e/index.ts`) leaves both the next rule and `getSourceFiles()` on the old read; a fresh
process lists `lib/e.ts`.

## Root cause

The shared read (`shared_of`, `native/crates/eess-ts-native/src/loading.rs:108`) is handed out again
while its tsconfigs read the same and its listed files keep their stamps. Resolution also read paths
that were absent and folders it probed, which nothing records, so a file created at one of them is not
seen.

## Fix

[Spike 0714](../spikes/0714-what-a-projects-file-list-depends-on-and-what-checking-it-costs.md)'s design: every disk read of a project's read goes through one recorder (a lint
refuses any other), no disk cache outlives one read (`types_only()`'s resolver), and the shared read is
handed out only while every path the read touched keeps its stamp, an absent one still absent. It is
the first half of [bug 0705](./0705-a-projects-getsourcefiles-reads-the-project-again-on-every-call.md)'s fix.

## Verification

- [ ] Red first: after a rule ran, a file created where resolution probed is listed by the next rule
      and by `getSourceFiles()`, as a fresh process lists it.
- [ ] The recorded cases unchanged.

Deferred: none
