# Bug 0551: an untyped mention pattern throws a `TypeError`

## Status

- **State:** Fixed — 2026-12-09. Fixed by the native rewrite: repro/0551 (mentions() with no pattern
  and with a string pattern): native refuses both with an ArchConfigError (a string pattern declined
  by name, rule-kind-not-ported) where stock throws a TypeError (finding 6080).
- **Severity:** Low — the run still fails, so nothing passes that should not. The message names a
  property of `undefined`, not the option the caller got wrong.
- **Origin:** self-found, 2026-10-25. Recorded rather than fixed in
  [plan 0550](../../plans/completed/0550-a-plain-mention-is-fixed-to-the-one-record-it-names.md), whose `foreign`
  option gets the check this one lacks.
- **Reported:** 2026-10-25

## Symptom

`mentions(corpus, { pattern })` checks only that `pattern` cannot match the empty string
(`packages/md/src/model/mentions.ts:50-57`). Node imports a rule file without checking its types
([ADR-015](../../../adr/015-the-kernel-extends-resolution-never-execution.md)), so a missing or
non-`RegExp` pattern reaches `re.source` or `re.flags` and throws a `TypeError`, not the
`ArchConfigError` a configuration mistake gets everywhere else.

## Repro

Against the built eess-md, 2026-10-25:

```js
mentions(corpusFromText({ 'a.md': '# A\n\nbug 0001\n' }), {})
// TypeError: Cannot read properties of undefined (reading 'source')
mentions(corpusFromText({ 'a.md': '# A\n\nbug 0001\n' }), { pattern: 'bug \\d{4}' })
// TypeError: Cannot read properties of undefined (reading 'replace')
```

## Fix

`validateMentionPattern` refuses a `pattern` that is not a `RegExp` (`instanceof RegExp`, the guard
`packages/md/src/builders/vocabulary.ts` line 170 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/terms_rule.rs`) uses) with an `ArchConfigError` naming the option.

## Verification

- [x] dropped-on-purpose — fixed by the native rewrite (see State); no red test was written in this
      repository. _Criterion as written:_ A red test: a missing and a string `pattern` each throw
      `ArchConfigError` naming `pattern`.
- [x] dropped-on-purpose — fixed by the native rewrite (see State); no red test was written in this
      repository. _Criterion as written:_ Fix to green; the eess-md patch changeset.

Deferred: none
