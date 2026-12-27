# Bug 0815: a reasonless waiver of one rule fails every rule with a finding in its file

## Status

- **State:** Fixed — 2026-12-19, on `fix/waiver-remedies`: a waiver with no reason is a finding of
  the rule it names, with a Fix in the id it names, and of no other rule.
- **Severity:** High — **false green, by following the remedy.** A waiver with no reason that names
  rule A (`// eess-exclude other/rule`) failed every other rule B with a finding in its file, under
  B's id, and its Fix said `Add a reason: // eess-exclude <B>: <why>`. Followed as written, that
  remedy rewrites the waiver of A into a waiver of B, which then excuses B's real finding on the
  next line: the build goes green. An agent follows a remedy as it is written
  ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 2). An enforcement reviewer
  measured it through eess-py: `# eess-exclude other/rule\nimport os\n` under the rule
  `app/no-stdlib` alone gave two findings; with the remedy followed, the build passed.
- **Origin:** self-found · building [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
  task 44 (eess-py's waivers), measured there first; recorded here because the defect is the
  kernel's and reaches released eess-ts, eess-md and every dialect. The number was taken on that
  branch, and its draft removed from it.
- **Reported:** 2026-12-19 · **Fixed:** 2026-12-19

## Symptom

eess-ts 1.0.4. `src/a.ts`:

```ts
// eess-exclude demo/no-other-call
export function f(): void {
  forbiddenFn()
  otherFn()
}
```

`eess-ts check` over two rules, `functions(p).should().notContain(call('forbiddenFn')).rule({ id: 'demo/no-forbidden-call' })`
and the same banning `otherFn` with the id `demo/no-other-call`:

```text
Architecture Violation [2 of 3]

  Rule: demo/no-forbidden-call

  This exclusion states no reason, so nothing records why the rule is waived here — and it is silently suppressing a real finding.
  src/a.ts:1 — demo/no-forbidden-call@…/src/a.ts:1
  Fix: Add a reason: // eess-exclude demo/no-forbidden-call: <why>. …
```

`demo/no-other-call` gets the same finding, rightly ([3 of 3]); `demo/no-forbidden-call` gets its
own call on line 2 ([1 of 3]) and this one, for a waiver that does not name it. Under
`demo/no-forbidden-call` alone the run has the same two findings, and rewriting line 1 as its Fix
says (`// eess-exclude demo/no-forbidden-call: <why>`) waives the call on line 2: green. The same
holds where `demo/no-other-call` is no rule at all, a stale or mistyped id: nothing else in the run
comes back red.

The enforcement review's measurement, through eess-py on [plan 0686](../../plans/completed/0686-eess-py-the-python-dialect-on-the-native-engine.md)'s
branch: `app/a.py` is

```python
# eess-exclude other/rule
import os
```

judged under the rule `app/no-stdlib` alone. The run failed with two findings: the import on line 2,
and on line 1 `This exclusion states no reason…` with the Fix
`Add a reason: # eess-exclude app/no-stdlib: <why>`. With that Fix followed literally, the build
passed.

eess-md reaches the same filter: a pointer rule `demo/pointers` over a document whose
`<!-- eess-exclude demo/other -->` sits above a dead pointer reported the waiver under
`demo/pointers`, with the same Fix.

## Reproduction

Red first, on 1.0.4's engine, through each public door:

- eess-ts's `.check()`: `packages/ts/tests/integration/a-waiver-is-judged-by-the-rule-it-names.test.ts` ·
  `it('a reasonless waiver of another rule is no finding of this rule\'s')` — the rule's findings
  were on lines `[2, 1]`;
- the built `eess-ts check`: `packages/ts/tests/cli/a-waiver-is-judged-by-the-rule-it-names.test.ts` ·
  `it('tells no other rule to rewrite the waiver in that rule\'s id')` and
  `it('a rule alone under another rule\'s reasonless waiver fails on its own finding only')`;
- eess-md's `.check()`: `packages/md/tests/a-waiver-is-judged-by-the-rule-it-names.test.ts` ·
  `it('a reasonless waiver of another rule is no finding of this rule\'s')`.

## Root cause

The parser's warning of a waiver with no reason (`warn_undocumented`,
`native/crates/eess-kernel-native/src/exclusion_comments.rs`) carried the waiver's file and line,
and the id it names only inside its message. The filters kept every such warning of every file a
rule's findings name, for any rule with an id
(`native/crates/eess-kernel-native/src/filters.rs:799`), and `undocumented_findings` made each one
a finding of the rule being filtered, in that rule's id: its element, its `ruleId` and the comment
its Fix tells the author to write. The waivers themselves were matched by id (`waived`), and the
stale notice was scoped to the rule's id on purpose; this one was not. Stock eess did the same
(`packages/core/src/execute-rule.ts` lines 162 to 167 at 8595143, and eess-ts's copy at line 295), so the
native engine copied it faithfully, and the kernel's pool recorded it (scenarios 46 and 47 of
`native/crates/eess-kernel-native/tests/eess_pool/filters.json`).

## Fix

- **The warning carries the id it names** (`ExclusionWarning::rule_id`, not written: stock's
  warning has no such field, and the hosts read the warning field by field).
- **A rule reports only a waiver it could be waived by.** `waivable_ids` is the rule's id and each id
  a finding the waivers test carries (a finding that keeps its own id is waived by that id, so its
  reasonless waiver is still reported, not dropped); `undocumented_findings` keeps a warning only of
  one of those ids, and makes its finding, element and Fix in the id the waiver names. In the kernel's
  row terminal too (`native/crates/eess-kernel-native/src/rows.rs`, `apply_filters_rows`), which
  eess-md's pointer rules reach: the eess-md test is the one that goes red there.
- **A reasonless waiver of another rule is not said by this one at all**, as a stale waiver of
  another id is not: the rule it names reports it where that rule has a finding in the file, which
  is where the waiver can suppress anything. A reasonless waiver that suppresses nothing for any
  rule is unreported, as it was for a file only its own rule reads; that is the stale notice's
  reach, recorded as [bug 0836](../0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md).

Decided from [ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 2 (the remedy must be
real on the path that produced it) and rule 3's corollary (a waiver is a one-line diff to green), and
[ADR-014](../../../adr/014-the-emitter-refuses-a-verdict-without-evidence.md)'s receipt: a rule's
verdict carries its own findings. The finding stays unsuppressable (`UNSUPPRESSABLE`).

**The recorded answers.** Stock's recorded answers keep this defect wherever a recorded case put a
reasonless waiver beside another rule's finding. Each stays recorded; native's answer is pinned as a
decided answer under this record (`native/conformance/SCHEMA.md`), 70 in all:

- the kernel's pool, scenarios 46 (the kernel's copy) and 47 (eess-ts's):
  `native/crates/eess-kernel-native/tests/eess_pool/decided.json`;
- eess-ts's command line, 60 runs over the fixture whose `src/block.ts:6` and `src/line.ts:5` hold a
  reasonless waiver of `fx/no-console` (every other rule's verdict drops it, with its counts, its
  exit code where the rule only warns, and its baseline):
  `native/conformance/cases/eess-ts-cli/decided.json`. Three of them were pinned already, under lab
  finding 6092; their answers changed again here, so their pins now name this record, the earlier
  cause kept in theirs;
- `eess-ts fix` over the same fixture, 5 runs: `native/conformance/cases/eess-ts-cli-commands/decided.json`;
- the corpus gate, one mutation in two formats (a reasonless waiver of `corpus/pointers-resolve`
  beside a finding of `corpus/broken-links`): `native/conformance/cases/gates/decided.json`;
- eess-md's host replay, one case (a reasonless waiver of `r` in a file the rule `q` holds, which `q`
  wrote once more for that finding): `native/conformance/cases/host/decided.json`.

Each pin was written from native's answer by the runners' own capture (`DECIDE_FROM_NATIVE`), after
a line-by-line diff of every one against stock showed only the reasonless findings of rules other than
`fx/no-console` (or of the rule each case names) gone, with the counts that follow from them. The
kernel's comparison with the reference copy of the corpus gate's filters
(`native/crates/eess-kernel-native/tests/md_corpus.rs`) makes the same decided change to the
reference's answer, and nothing else (`decided_0815`). Every other recorded case is unchanged.

Not in this fix: two commands of `eess-md-native`, `corpus-rest` and `mention-rule`, keep their own
copy of the filters for the record-mention rule (`native/crates/eess-md-native/src/mention.rs`,
`apply_filters`), which makes every reasonless waiver in a document a finding of that rule. No gate
runs them, and that rule takes no waiver at all, so it is a misleading remedy there, not a false
green; this repository's `check:corpus` goes through the kernel's filters and is fixed here. Its own
record is
[bug 0835](../0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md).

## Verification

- [x] Red test written first through eess-ts's `.check()`, the built `eess-ts check` and eess-md's
      `.check()` (Reproduction), red on 1.0.4's engine for the reason in Root cause, green after.
- [x] The remedy, followed as written, clears the finding ([ADR-009](../../../adr/009-agent-first-failure-surfaces.md) rule 2):
      `it('the rule the waiver names reports it, with a Fix in its own id that clears it when followed')`,
      and the other rule still fails on its own finding after the edit.
- [x] The kernel's own crate, both flavours and a finding that keeps its own id:
      `native/crates/eess-kernel-native/src/filters.rs` ·
      `a_reasonless_waiver_is_a_finding_of_the_rule_it_names_only`.
- [x] Sabotage, each row red once on a rebuilt library and restored (sha256 checked): 1. `undocumented_findings` keeping every reasonless warning (its filter on `ids` removed):
      red in eess-ts's `.check()` test, the CLI's single-rule test, eess-md's test, the kernel's
      unit test and the pool (scenarios 46 and 47); 2. `waivable_ids` dropping the findings' own ids: red in the kernel's unit test (the
      finding that keeps its own id); 3. the row terminal (`rows.rs`) keeping every reasonless warning: red in eess-md's test (its
      pointer rule is judged there).
      The CLI's two-rule test cannot see row 1: the run reports one finding per identical
      unsuppressable finding, so the copy made under the other rule folds into the named rule's.
- [x] The other dialects' waiver tests unchanged and green (core, eess-ts, eess-md, eess-gherkin,
      eess-crossvalidate).
- [x] The 70 changed recorded answers pinned under this record, each diffed against stock first;
      every other recorded case unchanged (`cargo test --workspace` and the host replays).
- [ ] `npm run validate` green — validation-owed: CI at the pull request's head.

Deferred: [bug 0835](../0835-eess-md-natives-mention-commands-keep-their-own-copy-of-the-waiver-filters.md), [bug 0836](../0836-a-reasonless-waiver-that-waives-nothing-is-reported-by-no-rule.md), [bug 0837](../0837-a-reasonless-waivers-finding-says-it-suppresses-a-real-finding-when-it-suppresses-nothing.md). The first is the
same defect in a copy of the filters this fix does not reach (two commands no gate runs); the
second, a reasonless waiver that waives nothing, which this fix left reported by no rule; the third,
the reasonless finding's message, which says it suppresses a real finding when it suppresses nothing
(older than this fix). Each was found by the fix's enforcement review or beside it.
