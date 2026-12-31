# Plan 1204: published releases of each dialect run on the tree's engine

## Status

- **State:** Draft — the second step of
  [spike 1173](../spikes/1173-an-older-dialect-on-a-newer-engine.md)'s recommendation, decided for on 2026-12-30 under the
  owner's delegation. Not Ready: "To settle before Ready" is open.
- **Priority:** High — a release admits older dialects on its engine, and nothing runs one there before it is published.
  Without this nobody notices that a form of an answer changed, and the number each request carries
  ([plan 1203](./completed/1203-every-request-says-which-form-of-the-answers-its-host-reads.md)) is raised only by whoever
  thinks of it.
- **Effort:** Medium — two pull requests, about a day each.
- **Created:** 2026-12-30
- **Context:** [ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clause 3, whose row
  for this is `pending`.

## Problem

Between the tags v1.0.0 and v1.1.1, one change to the engine made an older eess-ts misread three answers
([bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md)). It was found by a trial made
by hand after the release, and a rule had passed falsely. The suites run each host on the engine of its own commit, so none
of them can see it.

## What is to hold

- **When `native/` changes, CI runs published releases of each dialect on the tree's engine**, over written forms, and compares
  each answer with the one that release gives on its own engine, and with the tree's host.
- **One release for each way of reading that the range still admits, and not the last alone.** On engine 1.3.0 eess-ts 1.1.0
  had 25 wrong names of 36 and 1.2.0 none, so 1.1.0 runs beside 1.2.0.
- **An answer like neither fails the build**, unless it is written down as wanted with its record, as in every `decided.json`.
  The `*` that eess-ts 1.2.0 sees as a comment since
  [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) is the first of those.
- **What eess-ts gets through the kernel is asked too:** `checkAllEmptyViolation` and `tsconfigNotFound`. A changed form of the
  second would pass in silence today: `nativeKernelDecided` takes an answer it does not know for no refusal, and eess-ts goes on
  as if the `tsconfig.json` were there.
- **It can go red:** with the mend of
  [bug 1170](../bugs/fixed/1170-an-older-eess-ts-reads-a-star-as-a-name-on-a-newer-engine.md) taken out of the engine, eess-ts
  1.1.0 fails it, by name.

## Phases

1. **eess-ts.** The spike's 521 small files, one for each place a comment's line can break in 39 JSDoc tags, found all three
   misreadings; reading every answer of every node of them costs 43 s of processor time for one host on one engine. They, the
   releases to run and what is wanted are written down in the repository.
2. **The other dialects, in both host languages.** Over their recorded cases, which is where the spike looked and found none.

## To settle before Ready

- **Which releases.** A 2.x engine admits no 1.x dialect, so on that line the check has nothing to run before the first release
  after 2.0.0. If 1.x gets more releases, it is needed there at once. How the list is kept is part of the answer: read from the
  ranges the published packages declare, so that a release cannot be left out by forgetting it.
- **Where they come from.** npm and PyPI at each run, or kept with the build. A registry that does not answer must stop the job,
  never pass it.
- **What it costs in CI**, measured for each dialect.

## Out of scope

- What an engine does with the number, and the refusal by name of what a host's form cannot say. They belong to the first change
  that raises a number
  ([ADR-025](../../adr/025-the-engines-are-native-and-the-host-languages-write-the-rules.md) clauses 3 and 5). This check is what
  tells whoever makes that change that it is one.
- The engine that reads **more** than an older one did, so that a green project turns red: its answers are right, and no form is
  involved ([spike 1173](../spikes/1173-an-older-dialect-on-a-newer-engine.md), "What this does not answer").
