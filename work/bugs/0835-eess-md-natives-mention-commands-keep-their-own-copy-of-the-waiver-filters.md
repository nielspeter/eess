# Bug 0835: eess-md's mention gate keeps its own copy of the waiver filters

## Status

- **State:** Draft — recorded 2026-12-19 beside the fixes of
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)
  and [bug 0817](./fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md), by
  reading; not yet reproduced.
- **Severity:** High, if the reading holds — the same false green as
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md),
  for the record-mention rule of eess-md's corpus gate (`check:corpus` here, and any project that
  runs that gate).
- **Origin:** self-found · reading the family's copies of the waiver filters while fixing
  [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md).
  The same defect on another path, so recorded rather than added to that fix.
- **Reported:** 2026-12-19

## Symptom

By reading. `apply_filters` in `native/crates/eess-md-native/src/mention.rs` filters the
record-mention rule's findings with its own copy of the kernel's comment filters, and:

- makes every waiver with no reason in a document that holds a finding a finding of the
  record-mention rule, whatever id the waiver names, with the Fix
  `Add a reason: // eess-exclude corpus/record-mention-is-a-link: <why>` (the kernel's
  `undocumented_violation`, called with the rule's id). Followed as written, that remedy turns a
  waiver of another rule into a waiver of this one, which then excuses an unlinked mention on the
  next line: [bug 0815](./fixed/0815-a-reasonless-waiver-of-one-rule-fails-every-rule-with-a-finding-in-its-file.md)'s false green;
- adds the unread-mention findings (unsuppressable, `md/unread-mention`) after it tests the waivers,
  so a waiver of the rule over an unread mention is called stale, as
  [bug 0817](./fixed/0817-a-waiver-over-an-unsuppressable-finding-is-called-stale.md) was. Those
  findings carry another id (`md/unread-mention`), and the kernel's fix marks only a finding of the
  rule's own id (or none), so whether such a waiver reaches them is part of this record's question.

## Reproduction

Not yet run. To do, red first through the corpus gate: a document whose
`<!-- eess-exclude other/rule -->` sits above an unlinked record mention; the gate's finding on the
waiver's line should not be the record-mention rule's.

## Root cause

A copy of the filters the kernel's fix does not reach: `native/crates/eess-md-native/src/mention.rs`
keeps its own loop over `WarningKind::Undocumented` and its own stale notice
(`crate::findings::suppressed_nothing`).

## Fix

Not decided. Likely: the copy keeps only a reasonless waiver of its rule's id, as the kernel's
`undocumented_findings` now does, and marks a waiver over an unread mention as the kernel's
`reached_unsuppressable` does; or the copy is replaced by the kernel's filters.

## Verification

- [ ] Red first through the corpus gate, for each half.

Deferred: none
