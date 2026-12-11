# Bug 0634: eess-ts reads no waiver in an in-memory file

## Status

- **State:** Fixed — 2026-12-09. Fixed by the native rewrite: an in-memory ts-morph file with `//
eess-exclude` keeps both findings in stock and has badName waived natively, which reads the held
  texts (repro/0634; finding 6080).
- **Severity:** Low — fails closed: the waived finding stays red. But nothing says why, so the author
  of a test over an in-memory ts-morph project cannot waive a finding.
- **Origin:** self-found · the architect review of [plan 0632](../../plans/completed/0632-a-text-corpus-honours-its-waivers.md), 2026-11-06.
- **Reported:** 2026-11-06

## Symptom

eess-ts has its own copy of the waiver scan in `applyFilters`
(`packages/ts/src/core/execute-rule.ts` line 280 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-kernel-native/src/terminal.rs`)). It returns no directives for a path that is not on
disk, deliberately, so an in-memory project raises no warning per file. A waiver directive written in
an in-memory file therefore never applies.

## Root cause

The text of an in-memory file is in the ts-morph project, not on disk, and the scan reads only the
disk. It is the same defect as [bug 0520](./0520-waivers-in-a-text-corpus-are-refused.md)'s, on
eess-ts's path, which
[ADR-024](../../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md) leaves out
of its scope.

## Fix

Not designed. eess-ts holds the text in its project; whether it reads it there, or registers it as
[ADR-024](../../../adr/024-a-claimed-files-waivers-are-read-from-its-registered-text.md)'s kernel registry does for eess-md, is the design.

## Verification

- [x] dropped-on-purpose — fixed by the native rewrite (see State); no red test was written in this
      repository. _Criterion as written:_ Red first: a waiver in an in-memory file waives its
      finding.
- [x] dropped-on-purpose — fixed by the native rewrite (see State); no red test was written in this
      repository. _Criterion as written:_ A changeset naming `@nielspeter/eess-ts`.

Deferred: none
