# Bug 0835: eess-md-native's mention commands keep their own copy of the waiver filters

## Status

- **State:** Draft — recorded 2026-12-19 beside the fixes of
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
  and [bug 0817](./fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md); the first
  half measured by the enforcement review of their pull request, the second by reading.
- **Severity:** Low — a remedy that leads to another finding, in two commands no gate runs; no false
  green. A first version of this record said `check:corpus` had the false green of
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md);
  it does not (Symptom).
- **Origin:** self-found · reading the family's copies of the waiver filters while fixing
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md);
  corrected from the enforcement review's measurements. The same defect on another path, so recorded
  rather than added to that fix.
- **Reported:** 2026-12-19

## Symptom

`apply_filters` in `native/crates/eess-md-native/src/mention.rs` filters the record-mention rule's
findings with its own copy of the kernel's comment filters. It is reached from `mention::rule`, which
only two commands of `eess-md-native` call: `corpus-rest` (`src/cmd/corpus_rest.rs`, a timing
command) and `mention-rule` (`src/cmd/mention_rule.rs`, which the gate replay compares with stock's
recorded answers, `native/conformance/cases/gates/corpus.json`). No CI job, script or gate of this
repository runs either. This repository's `check:corpus` judges record mentions with eess-md's
`recordMentionRule`, which goes through the kernel's filters
[bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
fixed: measured, a reasonless `<!-- eess-exclude corpus/pointers-resolve -->` above an unlinked
mention gives the unlinked mention alone.

The copy:

- makes every waiver with no reason in a document that holds a finding a finding of the
  record-mention rule, whatever id the waiver names, with the Fix
  `Add a reason: // eess-exclude corpus/record-mention-is-a-link: <why>`. Measured through
  `corpus-rest`: the plant above prints `1 unlinked … ✗ 2 finding(s)`. Followed as written, the
  remedy is refused in turn: both the copy and `check:corpus` refuse every waiver of the
  record-mention rule (`corpus/record-mention-waiver`, `… takes no waiver here`), so the mention stays
  red. That is a remedy that does not hold on the path that gave it
  ([ADR-009](../../adr/009-agent-first-failure-surfaces.md) rule 2), not a false green;
- adds the unread-mention findings (unsuppressable, `md/unread-mention`) after it tests the waivers,
  so a waiver over an unread mention is called stale, as
  [bug 0817](./fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md) was. By
  reading: those findings carry another id, and a waiver of the record-mention rule is refused anyway,
  so whether anything there should be said differently is part of this record's question.

## Reproduction

A document whose `<!-- eess-exclude corpus/pointers-resolve -->` sits above an unlinked record
mention, run through `eess-md-native corpus-rest <root>` (or `mention-rule`): a finding of the
record-mention rule on the waiver's line. Not yet a test.

## Root cause

A copy of the filters the kernel's fix does not reach: `native/crates/eess-md-native/src/mention.rs`
keeps its own loop over `WarningKind::Undocumented` and its own stale notice
(`crate::findings::suppressed_nothing`).

## Fix

Not decided. Likely: the copy keeps only a reasonless waiver of its rule's id, as the kernel's
`undocumented_findings` now does, or is replaced by the kernel's filters. Stock's recorded answers for
`mention-rule` keep the defect wherever a recorded case has a reasonless waiver, so a change there is
a decided answer naming this record.

## Verification

- [ ] Red first through `mention-rule`, the command the replay compares.

Deferred: none
