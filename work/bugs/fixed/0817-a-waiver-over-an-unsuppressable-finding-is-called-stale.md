# Bug 0817: a waiver over an unsuppressable finding is called stale

## Status

- **State:** Fixed — 2026-12-19, on `fix/waiver-remedies`: a waiver comment that covers only
  findings no waiver may suppress is said to be refused, and why, never stale.
- **Severity:** Low — the finding still fails the build; the notice beside it sent the author the
  wrong way. It said the waiver "suppressed nothing. It may be stale", which tells the author to
  delete or move a waiver that does reach the finding, and learn nothing about why the finding stays.
  [Bug 0487](../0487-an-exclusion-refused-by-an-unsuppressable-finding-is-called-stale.md)'s defect,
  on the comment's path rather than `.excluding()`'s.
- **Origin:** self-found · building [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  task 44 (eess-py's waivers), on a trial project whose three failing rules were each a cause on one
  line, which the author waived; recorded here because the notice is the kernel's, for every
  dialect. The number was taken on that branch, and its draft removed from it.
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

eess-md 1.0.3. `bugs/conflict.md`:

```markdown
# C

<!-- eess-exclude demo/closed: the record is moved by hand -->

**Status:** done
**Status:** open
```

`docs(c).that().satisfy(predicateHaveField({ label: 'Status', forms: ['bold'], oneOf: /^done$/ })).should().notExist().rule({ id: 'demo/closed' }).check()`
fails on the cause, rightly ([ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md):
`Status is given twice (line 4 'done', line 5 'open'); keep one`, unsuppressable), and says of the
waiver above it:

```text
[eess] Exclusion comment for 'demo/closed' at …/bugs/conflict.md:3 suppressed nothing. It may be stale, or out of reach: a single-line directive covers only the NEXT line. eess-exclude-start/-end covers a region instead.
```

It is neither stale nor out of reach: it reaches a finding no waiver may suppress.

In eess-ts the same notice is said over a finding a caller's condition marks `bypassFilters`
(eess-ts's own judges refuse a subject they cannot judge rather than report it, so that is how an
unsuppressable finding with a place reaches a waiver there), through `.check()` and `eess-ts check`.

## Reproduction

Red first, on 1.0.4's engine, through each public door:

- eess-md's `.check()`: `packages/md/tests/a-waiver-is-judged-by-the-rule-it-names.test.ts` ·
  `it('a waiver over a cause is said to be refused, and is not called stale')`;
- eess-ts's `.check()`: `packages/ts/tests/integration/a-waiver-is-judged-by-the-rule-it-names.test.ts` ·
  `it('a waiver over an unsuppressable finding is said to be refused, and is not called stale')`;
- the built `eess-ts check`: `packages/ts/tests/cli/a-waiver-is-judged-by-the-rule-it-names.test.ts` ·
  `it('says the waiver is refused and why, and not that it may be stale')`.

## Root cause

`waive_by_comment` (`native/crates/eess-kernel-native/src/filters.rs`) kept a finding that bypasses
the filters before it tested any waiver against it, so no waiver was marked as reaching it, and
`stale_said` then called every waiver of the rule that waived nothing stale. Stock eess did the same
(`packages/core/src/execute-rule.ts` line 201 at 8595143 keeps it, and line 231 calls each unspent waiver stale). The kernel's row terminal
(`native/crates/eess-kernel-native/src/rows.rs`, `waive_rows`, which eess-md's pointer rules reach)
cannot meet the case: a receipt holding a finding that bypasses the filters is never handed as
columns, and the one such finding it makes before the waivers, `.excluding()`'s, has no place. It
says so in a comment and marks nothing, so no test there could go red for it.

## Fix

- **A waiver is tested against a finding no waiver may suppress, without waiving it.**
  `reached_unsuppressable` marks each waiver of the rule's id whose file and lines cover such a
  finding (one that carries the rule's id, or none). A finding whose `file` or `line` the host holds
  is not tested: stock never read either of such a finding, and reading one calls the caller's code.
  A configuration finding has no place, so no waiver reaches it.
- **One that waived nothing else is said to be refused** (`refused_comment_notice`, beside
  `stale_comment_notice`), never stale:

  ```text
  [eess] Exclusion comment for 'demo/closed' at …/bugs/conflict.md:3 covers a finding no waiver can suppress, so it waived nothing; it is not stale. That finding is not a verdict on the code: it says this rule could not judge what it names, and waiving it would pass what was never checked. Fix the cause its Fix: line names; the waiver applies again once the rule can judge that line.
  ```

  It sends the author to the finding's own Fix, which names the cause
  ([ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md),
  [ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md)), and keeps
  the waiver, which applies again to a real finding once the cause is fixed. Both flavours of the
  filters say it ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 2: a remedy must
  be real on the path that produced it).

- A waiver that covers nothing, or a finding of another id, is still called stale or is not this
  rule's to say, as before.

No recorded case's answer changed: no recorded scenario put a waiver over an unsuppressable finding
(the workspace's case runners, below).

Not in this fix: `.excluding()`'s notice of a pattern that matched only a configuration finding,
which the kernel's flavour still calls unused, is
[bug 0487](../0487-an-exclusion-refused-by-an-unsuppressable-finding-is-called-stale.md)'s, another
path with its own code (`excluded_said`). Two commands of `eess-md-native`, `corpus-rest` and
`mention-rule`, keep their own copy of the comment filters for the record-mention rule:
[bug 0835](../0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md).

Limits of this fix, each kept on purpose:

- **A finding whose `file` or `line` the host holds** is not tested, so a waiver over such an
  unsuppressable finding is still called stale. Stock never read those members of such a finding, and
  reading one calls the caller's code, which would change what the caller sees; dropped on purpose
  until a case needs it.
- **The notice's second sentence** ("That finding is not a verdict on the code: it says this rule could
  not judge what it names") holds for an [ADR-021](../../../adr/021-a-predicate-that-cannot-judge-a-subject-says-so.md) cause and an [ADR-016](../../../adr/016-a-bounded-instrument-limits-knowledge-never-the-verdict.md) instrument failure, which are the
  findings eess makes unsuppressable with a place. A finding a caller's own condition marks
  `bypassFilters` may say something else; there the first sentence (it cannot be waived) and the
  pointer to its own Fix: line still hold. Kept, because the wording is the kernel's and fits every
  finding eess itself makes; a caller's condition owns its own message.

## Verification

- [x] Red test written first through eess-md's `.check()`, eess-ts's `.check()` and the built
      `eess-ts check` (Reproduction), red on 1.0.4's engine for the reason in Root cause, green
      after.
- [x] Beside them, green before and after: a waiver that reaches no finding is still called stale
      (`it('CONTROL: a waiver that reaches no finding at all is still called stale')`).
- [x] The kernel's own crate, both flavours, a waiver of another id and one out of reach:
      `native/crates/eess-kernel-native/src/filters.rs` ·
      `a_waiver_over_an_unsuppressable_finding_is_refused_not_stale`.
- [x] Sabotage, red once on a rebuilt library and restored (sha256 checked): `waive_by_comment` not
      marking a waiver over such a finding (the call to `reached_unsuppressable` removed) reds
      eess-ts's `.check()` test, the CLI test, eess-md's test and the kernel's unit test.
- [x] The guard's file and id clauses, pinned after the enforcement review measured that deleting
      either left every test green (the file clause's deletion called a stale waiver refused, through
      the built CLI): the kernel's unit test now holds a waiver over the same line of another file
      and over an unsuppressable finding of another id, each expected stale. Sabotage, each red once
      and restored (sha256 checked): `reached_unsuppressable` without `c.file == v.file`, and without
      its early return on another id, each red in
      `a_waiver_over_an_unsuppressable_finding_is_refused_not_stale`.
- [x] The other dialects' waiver tests unchanged and green; no recorded case's answer changed.
- [ ] `npm run validate` green — validation-owed: CI at the pull request's head.

Deferred: [bug 0487](../0487-an-exclusion-refused-by-an-unsuppressable-finding-is-called-stale.md),
[bug 0835](../0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md). The first is
`.excluding()`'s path, the second eess-md-native's mention commands, each with its own code. The two
limits above are dropped on purpose, with why.
