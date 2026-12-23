# Bug 0621: the collapse merges two causes reported on one line

## Status

- **State:** Fixed — 2026-12-23, by [bug 0782](./0782-a-module-s-second-line-not-judged-is-listed-only-as-a-count.md)'s fix, on the branch `eess-py-0782`. Measured 2026-11-05 on
  `fix/0461-the-collapse-note`.
- **Severity:** Medium — the build stays red, but a cause and its remedy are dropped from the report:
  an author fixes the one shown, runs again, and only then meets the other.
- **Origin:** self-found · the enforcement review of
  [bug 0461](./0461-the-dedupe-note-says-one-option-for-any-repeated-config-finding.md)'s fix.
- **Reported:** 2026-11-05 · **Fixed:** 2026-12-23

## Symptom

One rule, `sections(c).that().areNamed('A').should().haveLink()`, over a document whose line 5 holds
two HTML links eess-md cannot read for two different reasons:

```markdown
## A

see <a href=./a.md title=a/b>x</a> and <a href=./b.md data-x=c/d>y</a>
```

reports two `md/unread-link` findings at `docs/p.md:5`, as
`it('two sites on one line with different causes are two findings')`
(`packages/md/tests/links-html-evidence.test.ts`) pins: one says to quote `href`'s and `title`'s
values, the other `href`'s and `data-x`'s. `dedupeConfigFindings`, which `eess-ts check` and
`checkAll` run over every run, keeps one of them, with the `title` remedy only, and appends
"Reported 2 times in this run under this rule id and subject; listed once." The `data-x` cause is
gone from the report.

## Root cause

At the native cutover the config-finding collapse is in eess-kernel-native
(`crates/eess-kernel-native/src/dedupe.rs`, about lines 7-20, keyed on file, id and element);
`dedupe-config-findings.ts` (160->80 lines) only calls it, and `builders/field-findings.ts` was
removed. The fix (a key that names the cause) goes there.

`keyFor` (`packages/core/src/dedupe-config-findings.ts` line 126 at 8595143) keys a configuration finding on
`(file, id, element)`, assuming the element names the cause. For `md/unread-link` the element is the
site's location, `<relPath>:<line>` (`packages/md/src/model/unread-link.ts` line 72 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/link_rule.rs`)), so two causes on one
line share a key. Read from the source and not measured, other eess-md producers key the same way:
`packages/md/src/predicates/section.ts` line 85 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/judge.rs`), `packages/md/src/builders/field-findings.ts` line 45 at 8595143 and
`packages/md/src/builders/vocabulary.ts` line 194 at 8595143 (moved at the native cutover to `proto/eess-native/crates/eess-md-native/src/terms_rule.rs`). [Bug 0420](../0420-a-failed-code-block-parse-is-misdescribed-by-the-kernel.md)'s
second symptom is the same merge for two code-block parse failures, keyed on the parser's
`name@version`.

## Fix

The key names what a reader tells two findings apart by: the line, the message and the remedy beside the file, the rule and the
subject ([bug 0782](./0782-a-module-s-second-line-not-judged-is-listed-only-as-a-count.md)). So no producer has to name its cause in
its subject, and none can forget to. This record feared that a preset's fan-out would be split where its wording carries a count:
measured, no recorded run and no test of it is (61 rule files and 2 host scenarios of eess-ts, 17 test files).

## Verification

- [x] Red first: the document above, one rule, through `dedupeConfigFindings`: both causes and both
      remedies survive (`it('two causes on one line are both in the report of a run (bug 0621)')`,
      `packages/md/tests/links-html-evidence.test.ts`).
- [x] Each producer named above: whatever its subject names, two of its findings are two where their words, their line or their
      remedy differ.
- [x] [Bug 0420](../0420-a-failed-code-block-parse-is-misdescribed-by-the-kernel.md)'s second symptom measured again: two findings.
- [x] A changeset naming `@nielspeter/eess` and the dialects whose users read it.
- [x] The gates, in the pull request.

Deferred: none
